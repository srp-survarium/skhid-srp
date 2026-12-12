| `rust/patches/src/mode_notice.rs`, `src/mode_notice.toml` | Patch 214: a mode's notice (the hud's `ModeNotice`, Blackout's, Freeze Tag's and Catch the Artifact's) only in each account's first three matches of the mode (`../docs/notes/mode_introductions.md`): srp's block's notices entry (tag 7, a byte a place) kept at the options' reads (`static_info.options_read`, `replay.options_read`), and the hud told `root.mode_notice(shown)` before initialize_match's enemy list (0x235709, after its `root.reset`): the local place's byte, shown without an entry (an older server), never in a replay; its tests are the crate's, the hud's the `freeze-names` harness |
# Client patches for 0.26g (build 2777)

The unreleased five-map lighting preview also restores 0.21 ambient and particle-light intensity
semantics for the ported School, Fort, Rudnya, Vostok and Mamayev day projects. It preserves
authored lights through the multiplicative pass, without room-specific
overrides, and removes the newer engine's ×3 particle-light gain only in those
maps' actual render scenes. Other projects and lobby scenes keep native behavior. See
[`three-maps-lighting-scope.md`](../docs/notes/three-maps-lighting-scope.md)
for scope, evidence, remaining resource exceptions and validation status.

What a copy of the **original** Survarium 0.26g needs to play on this server:
a patched `survarium.exe` and the login certificate. The game is not here;
the tools below work on your own copy. The patched exe itself is never
published.

**The revisions below are the releases'.** Each release sets its own
revision, the live exe's + 1, and builds with `--revision=<n>`; once it went
out, `release/release.sh` itself commits `REVISION = <n>` in
`patch_026g.py` and the `Revision <n>` row here (the UTC time, the exe's
sha256 without and with the server, the ZIP's, what it shipped) and tags the
commit it built `026g-rev<n>`. A feature PR never changes `REVISION` or
this table, even when it changes the exe: it describes its patch in the
sections below, and a server rule for it asks for `REVISION + 1`, the next
release's. The "Result" row is the build of the revision named in it.

| | |
|---|---|
| Original exe | `game/binaries/x86/survarium.exe`, 12 894 840 bytes, sha256 `ac33d9937015c2299bf62cc6b127cb308b48a3475b30fff2ddd65479ae3bf153` (the tools check it and refuse anything else) |
| Result (full patch, no embedded server) | 12 907 128 bytes, sha256 `9ef299c042d77e127d8e574176869c1e44ee4ae5de5e538576bbbe92fd277aa1` (patch revision 16); embedding a server changes the hash. With `--server=skhid.link:1234`: sha256 `b937e86fd561c2cd7267617717fed12de29f6b6a671efd24a875eb18e9173ad0`. Revision 15 was `b0bc3e02…7e5a` and, with that server, `e4368b3d…0ccd`. Revision 14 was `df9e6646…60ae` and, with that server, `0ad0132a…cf49`. Revision 13 was `7929b863…d842` and, with that server, `94c3b0fc…16ae9`. Revision 12 was `94318482…6aad` and, with that server, `9d43b199…9cc0`. While it was written (never released) revision 12 was numbered 14: with patch 27 as first written it was `770f7c04…5b09` and, with that server, `9bbca801…9e1d`; without patch 27 `9a09425f…ce16` and `14cd031e…79f9`. The never-released revision 13 was `c86d13fe…f4ab` and, with that server, `54a0658d…7971`; the never-released first revision 12 was `19586e8b…222f` and, with that server, `5deb3f4c…1441`. Revision 11, as the tool of `main` d0ea090 builds it (the replay fixes included), was `3f7e0488…2ffa` and, with that server, `5a5e18e2…0cc1` (before the replay fixes `bf289387…42c6` and `6b752ed0…c46a`); revision 10 was `c43bfd8a…ef85e` and, with that server, `c2188027…746b`; revision 9 was `03202d5e…20b7` and, with that server, `f30c3c66…11a1`; revision 8 was `9673dc5a…4756` and, with that server, `5701a96d…6aea`. With `--no-late-join` the tool gives the revision 4 exe byte for byte: 12 895 352 bytes, `3bd35a2078ab9288c1e30773cb4ade74f719fee15b2b5bc6ee39ca2f237d39fd`, and with that server `ae3ddf43f38eecb9e5080b10aa6b8397ce5dbed0f133b381461c82cb17329f25`, the exe of the players' download since 2026-10-13 15:36 UTC |
| Revision 5 to 10 | Revision 5 is revision 4 with patch 11, the late join (a player enters a match that is being played), and patch 12, a game that goes on without the focus. Revision 6 adds patch 13, three faults the first late joins of real players showed (the scoreboard without the newcomer, and two crashes); 5 and 6 play together, and a server asks for 6 because a game of 5 can be killed by a newcomer. Revision 7 adds patch 14: a newcomer with a grenade or a trap in a kit was never let in; it does not play with 5 and 6 (the order of a world's game objects is another), so a server asks for 7. Revision 8 adds patch 15: the game's clock is brought to the match clock six times faster after a start, a late join and a resync; it plays with 7 (nothing a match computes changes), and a server need not ask for it. Revision 9 adds patch 16, a newcomer's score on the scoreboard of the others was counted again at every rollback and showed an earlier match's score until its first, and patch 17, the team points drawn while a match counts down (the original kept the last match's until play began); it plays with 7 and 8 (neither is in the world), and a server need not ask for it. Revision 10 adds patch 18: at every spawn the new kit's weapons get a random state (their shots' spread) every game works out alike, where a game that had loaded a world during a match kept the other kits' weapons at 1 and went out of step when a player respawned into one, and patch 19: a game's first world of a match puts its kit choices (the world's) and inputs into the lists in time order, where a newcomer had respawned a player in the kit in use instead of the one chosen, and patch 20: a spawn gives the new kit's weapons the time of their last tick, and at a change of kit the fire mode, ammunition, chamber, aim and recoil, a new weapon has, where those were what the kit's last life left in the games that played it; it does not play with 9 or before (they part at a match's first spawn), so **a server asks for 10 (`SRP_MIN_PATCH_REVISION=10`), put up with the ZIP**. **5 was the players' download from 2026-10-13 23:27 UTC, 6 from 2026-10-14 00:44 UTC, 7 from 2026-10-14 02:26 UTC, 8 from 2026-10-14 03:48 UTC; 9 and 10 are not in a download yet.** Revision 5 is the first revision that does not play with the ones before it: such a game keeps room for twenty players in every match and sends other packets, so the server puts games from revision 5 on in a queue of their own (`docs/notes/matchmaking.md` section 9). A server that offers it asks for it (`SRP_MIN_PATCH_REVISION=5`), or its players are two queues that never meet. Against the revision 4 exe made the same way it differs in the revision byte, the 15 sites of patch 11, the two bytes of patch 12, four bytes of the ready hook and the headers of the two sections, and in nothing else of the original's bytes (the self-test's check 15). What was run and what was not: patch 11 below |
| Revision 11 | Revision 10 with patch 21: Team Deathmatch's death handler counts a death after the rule's own end (match.md section 37; below), and patch 22, a field-of-view setting (the video options' slider bound to `uro_fov`, which the camera follows, a scope's view staying the original's; a camera is not in what a match computes), and patch 23, a battery under the floor one stands on can be picked up (a use is in what a match computes). With patch 21 alone, made as the download is (`--server=skhid.link:1234`) it was `b728a80c62a8da6b0dca46de55236d1e7c4b010190f9c0fddf884e0c998d6ece`, without a server `985ca3410f024a9e391a8f6fd5750295d6c0add8185fc244245c15371400b75a`; both differ from revision 10 made the same way in six bytes (file 0x3054F1), the revision byte and the PE checksum, and in nothing else (compared byte by byte). It does not play with 10 or before (they part at the first death after a team is out), so **a server asks for 11 (`SRP_MIN_PATCH_REVISION=11`), put up with the ZIP**. **Not in a download yet.** The handler was run outside the game (`run_tdm_rule.ps1`); a game was not |
| Revision 12, first writing (never released) | Revision 11 with patch 24 as it was then: the game started only with a `resources.db` signed by Skhid's key; the retail one stopped it at start ("Resources archive is corrupted"). It differed from revision 11 in one call's target, the revision byte, the PE checksum and 413 bytes of `.srp`. 11 and 12 play together. **Never released; replaced by the revision 12 below** |
| Revision 13 (never released) | That first revision 12 with patch 25: the sign-in reports in byte 8 of the version field whether `%TEMP%\shell_32.dll` exists, a file one known cheat drops and never removes; the login server logs it. It differed from that revision 12 in two instructions at 0x380889 (a call and a nop), the revision byte, the PE checksum and 192 bytes of `.srp`. **Never released; patch 25 is in the revision 12 below** |
| Revision 12 | Revision 11 with patch 24 (the game checks no `resources.db` signature, so the retail archive and one with new files both start it), patch 25 (the sign-in reports `%TEMP%\shell_32.dll` in byte 8 of the version field, as the never-released revision 13 did) and patch 27 (the game mounts every `resources.db.patch_<n>` there, n = 1 to 255 in order, over `resources.db`; with no patch file it mounts `resources.db` alone, as before). Owner, 2026-10-16: this build is revision 12; while it was written it was numbered 13 and then 14 (the rows above), none of them released. Against the build numbered 14 (`770f7c04…5b09`) it differs in the revision byte (file 0x36FC66), the PE checksum, the call at 0xE7E3E (file 0xD723F: mount_all moved to +88h) and patch 27's code at 0x400 of `.srp` (file 0xC4AE00, 549 bytes before, 707 now: resources.db's reference of the state is let go once engine_world holds it, and a patch file that is there but cannot be opened stops the game), and in nothing else (compared byte by byte). Against the never-released revision 13 that build differed in the five bytes of the call at 0x135D3 (file 0x29D3), the revision byte, the PE checksum and the 413 bytes of the first revision 12's signature code at 0xC00 of `.srp`, now int3 padding, plus patch 27: the five bytes at 0xE7E3E, the six at 0x147E0 (file 0x3BE0) and its code at 0x400 of `.srp`. 11 and 12 play together: nothing a match computes changed. Run in a game: the build numbered 14 (`770f7c04…5b09`) mounted patches 14, 15 and 16 made by our writer in Wine on 2026-10-16, and they worked; its quit was not watched, and this build, with patch 27's fixes, has not been run. **Not in a download yet** |
| Revision 13 | Revision 12 with patch 28: the transparent effects (forward_default) scroll their textures as in 0.29 when a material asks for it (`use_uv_scrolling` and the four `*_map_scroll_*_direction` values), and the renderer binds `scene_slomo`, which 0.29's shaders multiply the time by, to 1.0. With the retail `resources.db` no shader the game loads changes (its `shaders/masks` lists no scrolling for `forward_base`); the scrolling shaders come with a `resources.db.patch_<n>` (London). Against revision 12 made by the tool of revision 12 (`bbba328`) from the same original, it differs in the three sites at 0x1D90DC (file 0x1C84DC, 7 bytes), 0x1D94CB (file 0x1C88CB, 7 bytes) and 0x14990F (file 0x138D0F, 10 bytes), 540 bytes at 0xB00 of `.srp` (file 0xC4B500, of which 503 differ from the int3 padding there), the revision byte (file 0x36FC66) and the PE checksum, and nothing else (530 bytes in all; compared byte by byte by `check_forward_scroll_026g.py --rev12=`, with and without that server). Rendering only, nothing a match computes: 12 and 13 play together; a server that offers a patch with the scrolling shaders asks for 13 (it must anyway: `SRP_MIN_PATCH_REVISION` is at least the highest patch). Written as revision 15 on the never-released build numbered 14; the number 13 of the never-released build above was never in a download. **Not in a download yet; not run in a game** |
| Revision 14 | Revision 13 with patch 29, "Watch replay" (below): the lobby's link callback starts `updater_skhid.exe` beside the game for a link `replay <id> <token> <sha256> <size>` and opens nothing else, where the original opened any text the server sent with ShellExecute. Nothing a match computes: 11 to 14 play together, so the minimum stays what it is; a server sends a replay link only to a game of 14 or more. Without a server sha256 `df9e66463bd8cb4bc4fa2536d87bc39fd7bfa8b17a0ebd184cb18392264a60ae`, with `--server=skhid.link:1234` `0ad0132a767dc87c571065b1c9cbe7071f152ae5fc26cc1b5f0fbdc629ebcf49`; against revision 13 made the same way by the tool of `main` decacfa they differ in the six bytes of the hook (file 0x27C1B6), the revision byte (file 0x36FC66), the 472 bytes of code at `.srp`+220h (file 0xC4AC20) and the PE checksum, and in nothing else (481 bytes; compared byte by byte). Written as revision 13 (and before that 12) while other patches took those numbers; never released under them. Released 16 Oct 2026, 15:10 UTC, with London as `resources.db.patch_14` |
| Revision 15 | Revision 14 with nothing else changed: the revision byte (file 0x36FC66) and the PE checksum, and nothing else (compared byte by byte with revision 14 made by the tool of `main` 374c349). The release that brings updater 0.3.0 (patch mirrors, the quick check) to the players needs a revision above the live one. 11 to 15 play together. Without a server sha256 `b0bc3e028edcc831d918fae7dab95de90576cea76a75613cf86acc26156f7e5a`, with `--server=skhid.link:1234` `e4368b3d6eb613535c7d22faea3e9339c2143e44668417069fb5afbdef740ccd`. Released 16 Oct 2026, 16:28 UTC |
| Revision 16 | Revision 15 with nothing else changed: the revision byte (file 0x36FC66) and the PE checksum, and nothing else (compared byte by byte with revision 15). For the server release of the weighted map draw (#138) and the release flow (#139); 11 to 16 play together. Without a server sha256 `9ef299c042d77e127d8e574176869c1e44ee4ae5de5e538576bbbe92fd277aa1`, with `--server=skhid.link:1234` `b937e86fd561c2cd7267617717fed12de29f6b6a671efd24a875eb18e9173ad0`. No content patch of its own |
| Revision 17 | Released 2026-10-17 12:30 UTC (tag `026g-rev17`, `main` 8511083). Shipped: #143 AGENTS.md: releases set the revision and tag; where the game's symbols are; #141 release.sh: the go first, the maintenance at once, the build during the countdown; --now; #142 0.26g: every map from the game data, nothing by level; #144 Launcher without SHOP, site without the silver and gold exchange; #145 release.sh: each release sets its revision (live + 1) and records and tags itself; #148 The third kit for every account, premium or not; #149 One cosmetic worn by many items (exe patch 30: taking it off names the item); #151 Replays of older games: refused, said why; a release raises the oldest replayable revision; #150 Patch 31: a kit chosen before the match starts is played at once; #152 Patch 31: the switch looks only at the match's places and always gives the new kit its protection. Without a server sha256 `8c37032d49548ed1bf697552dbf67ac509d63e7901f3bf325bf330d613b6b73b`, with `--server=skhid.link:1234` `441c84cdae515490212222e4a1d1a27e3dc3061a3432c691ed9f7f957b354af7`. The ZIP: 6861547 bytes, sha256 `195586fa8ebe24e725824594e715975445c1f95322fe330e4824c20c1f83a989`; the server data: sha256 `83d4593ad75dd6e467bca72b74baf4560896fbf8f45f2ff400b312ace4578e92`. Its content: `resources.db.patch_17` (76740663 bytes, sha256 `807b0e784c679a41009940d56ee76919d2bb5f14559154b927faf43405624081`) |
| Revision 18 | Released 2026-10-17 15:38 UTC (tag `026g-rev18`, `main` c5e6d39). Shipped: #157 Revision 17's SVD: 10 damage points less, checked on the candidate data; #156 026g client patch 33: the archive reads' order is a strict weak ordering; #160 026g client patch 35: a baked camouflage texture missing from the baker's list is baked again instead of stopping the game; #161 patches.tsv: patch_17's Google Drive mirror; #163 Shop: the factions' camouflages, the Vityaz and the Lancaster are sold; #162 Client patch 36: the memory arena "ai" is 4 MiB instead of 256 KiB. Without a server sha256 `b0246d0b8580572cc8171c1004352d0ed29d9e0dfc7da06a08f61bf4bf8fe272`, with `--server=skhid.link:1234` `7e89aec6a9d2ec816aad8e66626a0a0da7bcc825be22404d2441de896317353b`. The ZIP: 6861516 bytes, sha256 `04b5adbe9bdcb35e3732d2ca937520cd64aaaa353adc14778bd69b89eedd8f9f`; the server data: sha256 `c72d63c3b5dfdbc07a3a71f53344cf73d736582cbe94f912a415e070f79ef983`. No content patch of its own |
| Revision 19 | Released 2026-10-17 18:12 UTC (tag `026g-rev19`, `main` 7686a0b). Shipped: #168 Release of weapon scopes and the 0.29a3 weapons: #153 + #155 + #159 on main. Without a server sha256 `6f3b1c62054f3ba08766317207dd1237ad24a9a4bba481721fd9b701ecbb3930`, with `--server=skhid.link:1234` `ce4062cec6254bdcea1d2d469679c4971ab25872f1a502b309ccfa2d8ac90a4d`. The ZIP: 6861910 bytes, sha256 `47da8e2ee40b7345ef5061db8bd0e393d0d04b0848768cdb280333a72e3be45b`; the server data: sha256 `ae651889c2d9a2c9bf24d120ae530082e430ed4a6bb144803de811cd9c817642`. No content patch of its own |
| Revision 20 | Released 2026-10-18 02:10 UTC (tag `026g-rev20`, `main` a5ffe98). Shipped: #171 Squads of two: SRP_SQUAD_SIZE, an invite into a full squad is refused; #172 Revert "Squads of two" (#171); #175 0.26g matches: 8 a side by default, not 10. Without a server sha256 `6932dc7716c47b1cf4b6848768001de3ce7d10c113be14411b0ed878aeea504f`, with `--server=skhid.link:1234` `c064bbd72d137492992f3afe4a6872f9895d07d7056d9a15ddd3ad925b7743cc`. The ZIP: 6861910 bytes, sha256 `bca1f8b57fcf367e4bec9877b10e8b5fd50a1397193073405144c455ba74d7b6`; the server data: sha256 `40af0a1106207a47acf04577fe40c399af04dc911bccfbe7abb63e3e3aa7495c`. Its content: `resources.db.patch_20` (464470411 bytes, sha256 `7830ce1f175ea69c0e5fe34dbd3a47dfd6d606f102ff451422cf71471c723cc1`) |
| Revision 21 | Released 2026-10-18 14:43 UTC (tag `026g-rev21`, `main` 37bb872). Shipped: #164 Crash reporter zips its dump (SRP-crash-…-N.zip); #177 BugTrap: automatically localize crash reporting instructions; #182 Weapon balance 1: calibre-correct piercing, over-performer cuts, beginner rifles, SVD 5 rounds, magazine line on the card, stamina-bonus and sight-glow fixes. Without a server sha256 `c2a77b24eab7663902c2ee4ca82398b80d7ac894b777d37a60dae39a50bdb9b5`, with `--server=skhid.link:1234` `48dc9a2b73570a442200761f0cc4e1bda8a6e11fef253028c11d8521260bbcb8`. The ZIP: 6881533 bytes, sha256 `073e3b7c24ffc237613baba058fef79f6f461c695d6f1da4b99f104388cfce39`; the server data: sha256 `bb43a6f64da4ecfea32af05ca2736a240a1e7d887f0ff371aa29943f73938ec7`. No content patch of its own |
| Revision 22 | Released 2026-10-18 21:55 UTC (tag `026g-rev22`, `main` b4e7cea). Shipped: #184 Changelog: game update 21; #185 Shop: stop selling the Russian and Belarusian flags and coats of arms, the USSR flag and the red star; #187 Admin page: reset a forgotten password while srp runs; #186 Site: damage calculator tab (/damage), English and Ukrainian; #189 Password reset: close the sign-in race, write only the account, report errors. Without a server sha256 `6d082912ea51f6098b51c0ceba06341c2f4b6efd463e1e9ad3f275b0819987ef`, with `--server=skhid.link:1234` `f9e9dbeb45eed7a690d0e8f228c864beef4098546dbd60196546c609ed2462c6`. The ZIP: 6881533 bytes, sha256 `81d40f91c49f93487ba7df702e2a53f7af36df422a5633727005b6f822c9e399`; the server data: sha256 `c5615e24624e4cb146fceaefc9925fa20987fee0c5cf6333764cc8a094233dda`. Its content: `resources.db.patch_22` (845094613 bytes, sha256 `8d89d7a472d3659f370822212874aa237edb2257c8a3640d70c21c6fda0c65a5`) |
| Revision 23 | Released 2026-10-19 10:52 UTC (tag `026g-rev23`, `main` 2145a91). Shipped: #191 Site in the calculator's look; calculator: healing table, play-area map, aligned bonuses; #192 Damage calculator: armour picker by icon and level, item protection by its bonuses; #193 Website: Maps tab (spawns, batteries, chargers, containers, artefacts); #194 Reroll offers three on items of few types; backpacks may roll health regeneration; #188 Patch 31: before the start a drag turns the camera and the wheel moves it, as in the lobby; #180 Match native game memory defaults to launcher budgets; #178 Fix launcher crash when an install starts with stale status information; #196 Shop: sell the STK2 Novice's knit cap to everyone; #197 Site: Maps tab and calculator built with revision 23's patch. Without a server sha256 `bccb7d7b905112cbcf2cbe156a44774520b34a8de6370fe752b51c5281edb9a2`, with `--server=skhid.link:1234` `d4154dbefef865457f7c363b823995e009c419ec1b7c895ae8eb85811714186e`. The ZIP: 6881868 bytes, sha256 `a946f4442433d59c09ca41b311907ab13de1d2c64442c42a0b01325204608e38`; the server data: sha256 `fdee2965e1a16ae26a27ddb7ee414af65a44676ae43048861716b482b7fe4d89`. Its content: `resources.db.patch_23` (55877739 bytes, sha256 `f504ed4ceba7642df009dede3405236a4774f728c500f736f5a4921fe33141b0`) |
| Revision 24 | Released 2026-10-19 18:03 UTC (tag `026g-rev24`, `main` c52751b). Shipped: #204 Patch list: Google Drive mirrors of patches 19 to 23; #202 No tutorial: new accounts start with 10k silver, 500 gold, the Scavengers and ammo; #203 Rooms: every PvP match is a room's (the in-game Rooms window); the old queue goes; #206 Patch 39: the Tab list shows the places in the match, none whose player left; #207 Site: Maps tab and calculator built with revision 24's patch. Without a server sha256 `f1e91352927aeeda9aaae91d18eea88d5cfccdf979dfc4e56b102a37c378b9c0`, with `--server=skhid.link:1234` `809177184f37f8d69bb8edac8404c1f0ff1559dfe3f88a2e27959ce48988aaf5`. The ZIP: 6881999 bytes, sha256 `da6136600bf68e95d26f6c316873ccc746acf9c620036c00f32734ea78a8d536`; the server data: sha256 `6e0631e74542aa0c0eb92321c733062c02945590b57dc186a6560879e83e5f7a`. Its content: `resources.db.patch_24` (40387410 bytes, sha256 `c87623b9f80238a6b9c21507bd194bfbce6622cfd26b3a6be66839c9046a21b4`) |
| Revision 25 | Released 2026-10-20 08:36 UTC (tag `026g-rev25`, `main` 1948a6d). Shipped: #213 Lobby: every Get Gold opens the exchange, not the online store; #214 Exchange: a typed amount over the balance becomes the most it pays for; #215 Lobby: Buy on an owned item: modified ones too, no "already purchased" question; #216 Lobby: craft window: right-click Buy and Sell; Continue and Exit after an upgrade; #217 Lobby: Optics in a weapon's right-click menu (opens the scope editor); #201 Patch 38: spotting has no cooldown, and a battery's body spots it (simulation change); #200 Fall damage as in 0.27: fatal_damage 1.0 (simulation change); #205 Patch 40: a model's LOD and screen factor at a wider field of view are the original's; #212 Rooms: the map vote runs until the match starts; #218 Lobby movie: one driver builds every lobby change, in order; #219 Rooms: the room's window under a match's results; #210 Late joiners: fewer players first, then the side they played on, then the balance; #211 Rooms: a member sees it is in a room (yellow tab, red Leave room); #222 Ukrainian: the Duty faction is Долг; #209 Late joins: a failed joiner closes nothing, and no joiner waits for a game that is not playing; #221 Battery pick-up 20 % faster (take_time 0.6 -> 0.5); #199 Release: rebuild the Maps tab and the calculator from the release's patches; #224 re-kit 0.26g: weapon draw/holster, the modifier getter, the battery's states. Without a server sha256 `12006dd9346171e3fcadbd6ac1b63fed7e0c73ca7e4c031198bc371d24f9a8b4`, with `--server=skhid.link:1234` `0142022a113c03c61e1cb9cc1658d68e0e9d1ba6b04886f48785a43441396ca1`. The ZIP: 6882118 bytes, sha256 `6e27343932698b25a5b707be7121dffe93ae1988ab5eef6e8bedd17670fa9a0d`; the server data: sha256 `781087d5fdc07c0651fa1d8599a30a749b4819a5c4e4cb8d68f3deb502395288`. Its content: `resources.db.patch_25` (40649751 bytes, sha256 `cf5078143de863dceefc3976575ac94f08b9e5672d95bbff7522bd1ef3b076ac`) |
| Revision 26 | Released 2026-10-20 20:38 UTC (tag `026g-rev26`, `main` d7b9ca0). Shipped: #228 Clippy clean, and clippy in the dev process (AGENTS.md); #229 Rooms: the create window remembers the last room made by hand; #236 Patch 43: the player's own row in the Tab list is gold; #232 Rankings: right-click a player to see their equipment; #233 Rooms list: the selected room's players below State; right-click for their equipment; #234 Rooms: a match starts at the room's minimum, or is called off; #237 selftest: the relocation-under-site checks include one starting 3 bytes before; #240 Admin page: take silver, gold and items from an account, with a preview; #243 Drop cards: one per player of a match, own matches only; log sales and exchanges; #242 Weapon balance 2: AK-12 50 / 35 (premium: silver only), Socom16 damage 60; #239 Battery events pay per match at most as many times as the map has batteries (anti-farming); #245 Rooms with a PIN: their matches pay no rewards. Without a server sha256 `f02c1534a7631cc8eb628ed80a3e4d397e2826d6ca74e8521c253dfa7e431d2c`, with `--server=skhid.link:1234` `865d79efca2fac450f01938b5a22add57a7a551d570e9269db159542f9cc9c01`. The ZIP: 6882132 bytes, sha256 `ced6f17ed2e61622846da4f88b820a73185691950baeb33324698e1835ccc6ae`; the server data: sha256 `c7bb103a116ed7564b30c92dfe85429c5b3cb839ea7a42810487dc3469b8fa4b`. Its content: `resources.db.patch_26` (40426564 bytes, sha256 `42d9161d2c1ee9cf89a04015f1b6daa071922bf6f72f6dfdaf3c63d0e76fa17c`) |
| Revision 27 | Released 2026-10-21 13:10 UTC (tag `026g-rev27`, `main` 750277f). Shipped: #248 Flash movies as committed ActionScript source (baseline: all eight trees rebuild exactly); #253 Rooms: room chat and Join room from a friend's menu (source tree); #247 Fall damage: how speed counts; #254 Rooms: who came by Play leaves its room after the match it played (without squads); #255 Rooms: a restarted game learns its room before the room plays with it (source tree); #256 Replay tests: fixtures of today's revision, not 11-15; #257 Rooms: Switch room as the game's normal button, with why to switch; #259 Client programs: ordinary Windows binaries (std, static MSVC CRT, version info, icon); #258 Updater: PLAY only for a game the server lets in; release puts the ZIP in before srp starts; #260 Weapon balance 2, retuned: AK-12 piercing 40, Socom16 damage 70; #264 HUD at 4K: hit marks and crosshair centred at any UI scale; #265 Weapon balance 2: the A-545 takes 0.28a's nerf; #266 Grenade bounces louder: impact sound settings (content-edit grenade-bounce-1); #261 Results screen: drop card slot greys once used or refused; messages show over the screen; #262 Lobby source: names for every placeholder, named numbers in every movie; #263 Golden weapons: only the silver bonus, as the weapon's own modification; upgradable as the plain weapon; #267 release/build-content: the next content patch from a manifest of what should be live; #268 Reroll: keep the old modification (the price stays paid); #269 Ported masks: the Army balaclava (1823) and five 0.69d masks, one content patch; #270 Patch 46: on the death screen a drag turns the camera; the wheel does nothing; #271 Death poses 1: remove the face-down death pose that looks into the arms; #272 Crouched steps audible at 40 % of walking; #273 Weapon camo, the workbench, decals and instant preview (#244) on main for revision 27; #274 Grenade bounce retuned: only the distance preset changes (mid_range). Without a server sha256 `8c25b2d9deda746a53f218380b3acafa76241697b6238d231817bfe6300f1147`, with `--server=skhid.link:1234` `459031e87bdce63a1564eb84df2de81079a878c8444603a6ecf0aac59641b2f6`. The ZIP: 7089320 bytes, sha256 `0a691de4291013660132de5dd09b2eaa46451c5109b0ae683f538c6af21af4a9`; the server data: sha256 `334ac3b45ebaaa6538d541cb861c73b94515afce4d3f5b782e12f3735eff1d4b`. Its content: `resources.db.patch_27` (311105123 bytes, sha256 `7c540c3de5aee63b5c2e856eaea8276df4f6bbfe3bf8a42054f8aab27ed548ab`) |
| Revision 28 | Released 2026-10-22 14:12 UTC (tag `026g-rev28`, `main` 62a2b51). Shipped: #276 Rooms: the results stay open when Play's member leaves the room after a match; #277 One pocket an item type (server rule, kit migration, lobby drop targets, 4th-grenade fix); #278 Battery modes: respawn 10 s; #279 UI at 4K: Esc menu, Settings, cursor, replay controls and lobby pop-ups take the 1080p scale; #281 v0.11 maps: spawn protection 6 s; #280 Patch 49: the game stops at its start without a patch its release requires; #283 Lobby: item search (always open, typing starts it, levels and kinds) and lobby keys (R, Enter, Esc); #290 Golden weapons: the shop and bundles show the silver bonus again; #292 Rerolls: no wait between silver ones; no Upgrade at three modifications; #291 Lobby: best bonus in gold, and the bonus range in the reroll window; #284 Release overlay test: expect required_patches (after #280); #287 Content: 38 decals and the Steam camouflage from 0.69d; #293 Premium armour: its bonuses rerollable modifications of its own, upgradable as the plain piece; #294 Crafts: a golden item is a donor for its plain one too; #295 Lobby: compare with the item being upgraded; premium bonuses in gold; #296 Patch 52: a key in the lobby no longer kills the game when the focus is on a dead object; #298 Lobby: craft list and compare colours; sight card's kit weapons in gold; character menu in the shop; #299 Shop: Attachment on a kit item no longer crashes; its window lists the inventory; #300 Rooms: browse All rooms from a room (My room / All rooms tabs); #301 Lobby: no New Year tree, gifts or Christmas sound; two bulbs light the workbench; #302 Lobby: the camera turns again after the upgrade window closes. Without a server sha256 `aa7aa0ade158204397b50e3312df3700b837b8d93b85e5dc61cbbca91dadae88`, with `--server=skhid.link:1234` `9bbdfc89b09b1b98a2f0b69d337332bd5894e792c0f18f3792e69cd234bd5baa`. The ZIP: 7089347 bytes, sha256 `dee77d8b81a43acd7453e6ad8284843bb2d803af4a5a2d019c77ed10390ff496`; the server data: sha256 `ca6badd576aedd00d86a072aeb49a8b93bae62611cd9a5f0b94bff4dab542607`. Its content: `resources.db.patch_28` (96458122 bytes, sha256 `6174bd30b426b1d1c73db0b738832a895d4f28639b4cb629fa93533088ef5830`) |
| Revision 29 | Released 2026-10-22 14:57 UTC (tag `026g-rev29`, `main` 16a4969). Shipped: #304 Pockets: equipping a medkit, grenade or trap works again (rev 28 regression). Without a server sha256 `2ffb4b5306923ea06a9e128d7d6e8c59e516774445adea8f8e07ec291fde86f3`, with `--server=skhid.link:1234` `8d74468acf0ebe88a1b1fb8454681b4e473c40190d2f437e905850422f0c8d8e`. The ZIP: 7089349 bytes, sha256 `7bc077c1404f59de8e4f05ec4c875c8fd5b779b92751bd551d0f555a4eec7682`; the server data: sha256 `3079fef7c91ba463e57cdeef10ad80ebdc17aa60c4b59c966cd0c40e37c33ec8`. Its content: `resources.db.patch_29` (42888467 bytes, sha256 `a36e6f77f707a33519a6c1061f6f4a1a6e7a1d2e5fc9cb3598a479f4d753b7b6`) |
| Revision 30 | Released 2026-10-23 04:36 UTC (tag `026g-rev30`, `main` 261dd6e). Shipped: #297 Research (mode 5) as 0.27d shipped it: exe patch 53, 25 maps, hud, lobby, srp (for the release after revision 28); #307 Generic tooling: .srpx arena, call-shape models, content value-type check; #310 Research: review fixes (slot 7 argument order, scoreboard, draw at the goal) and slots driven through the game's caller; #309 Any modification of an item may be rerolled; #306 Ban texts: no prohibited-software header, a neutral fallback reason; #312 Lobby: the Attachments window opens again after it was closed once (rev 28 regression); #313 Patch 48: an upgrade window closed at once leaves the kit's weapon in the hands; #308 Artefacts buffed: Spring's aim time and no slow, Lifebone's full heal, one press for every artefact of a kind (patch 54); #317 Engine-function library: plain cdecl calls into LTO-ABI engine functions, checked against the re-kit rows; #320 Exe patches: link the arena (.srpx) from C/NASM sources, no pinned addresses; #314 Kit presets: five kit sets, the active one is the kits, a Character dropdown, and a preset offer on room join; #321 Lobby: Play and the rooms' entries greyed until the reasons are known; a refused Play closes the rooms window; #324 Shop shows only the bundles: reputations again after the price list; #322 Reliability never rolls: upgrades, rerolls and drops leave it out; #323 Updater: a file Windows Security blocks stops the update, never "up to date"; #325 Artefact hints say the new numbers (Spring, Lifebone, Onyx); #326 Reroll window: remove the one-modification lock code left after #309; #327 Upgrade: a failed craft no longer takes a modification away; #328 Reroll window: the game's own Cancel in place of "Keep old"; #329 Craft window: Buy from its slots; the TT-33 in the shop at 500; #315 Patch 45: the camera flies to the bench at once; #330 Research HUD: "Capturing unit..." on one line, not "Captu". Without a server sha256 `0aafdae2e9a091a3d1e33622295a5cc9705e9304774d92d90d2a517789993308`, with `--server=skhid.link:1234` `be00472e81cb8e70dcd956f64f4f0729933feea674c449543f64f6b6fdf6562d`. The ZIP: 7101063 bytes, sha256 `910982bc2febdd49a06a0e7c605b26a07bab908c97a58ffdd636455c2f58572f`; the server data: sha256 `44e48efbef974ac53655df9e6315fbdbd858ae6cda151cb719fd2e742e1f38ba`. Its content: `resources.db.patch_30` (72222773 bytes, sha256 `ddcd540ab7135b821740170c7424a00a526de6597d6e06a2d1c1862f75642cd1`) |
| Revision 31 | Released 2026-10-23 13:10 UTC (tag `026g-rev31`, `main` c106d42). Shipped: #334 Modification window: hovering the item shows its stats tip; #332 Shop: a kit item's menu acts on that item (Modification refused on rev 30); #336 T16: Regeneration modification works, it is just small (findings + re-kit rows); #333 Research HUD: units under the timer from the first frame, below the respawn line; #339 Crouched steps fire: the moving crouch clips get the step event channel (T27); #340 Larkspur (Lifebone): active cooldown 15 s -> 45 s; #338 Lobby: Autorepair box gone, Autobuy on by default, larger loadout switcher, inventory loadout badges; #337 Protective mask (1816) is just a mask: worn with a helmet (T28); #341 Master set: its camouflage net drawn as a normal alpha-tested material, not a glass-like forward one (T31); #225 Patch 42: dynamic anomalies as the release had them, on London and Cologne (exe, data, bots); #342 Match HUD: keys 1/2/3 pick a kit and Hide chat in match (patch 58, T29); #345 Take the dynamic anomalies (#225, patch 42) out of revision 31; #349 Lobby: Esc closes the topmost modal only, from one modal stack; #350 Esc follow-up to #349: box over results, invite Esc hides, craft search, loading, dropdown order; #352 Research: count captures in the player's own kit cell; #353 Research HUD: units back at rev 30's height. Without a server sha256 `cd3a02919d3da190b7f5aaad0fdfe237fa1f73e2759e8a54cd2ad49e1971220a`, with `--server=skhid.link:1234` `0c302c8c409fb7f061d63219d65e8ff730c4cb1d5f9aeea59d546d90ae514283`. The ZIP: 7101346 bytes, sha256 `e261c267733ee2794ddb47edc8c97b095cfa32addbb74314aed01b71845bdd36`; the server data: sha256 `f0c992ad35bb698d006891ac383af800e97204bffe99f250d56066557933e435`. Its content: `resources.db.patch_31` (54639459 bytes, sha256 `ba1428be44e4c161681780b9eff0e52755f370fd49fb8b0c929db6e0813fa6b2`) |
| Revision 32 | Released 2026-10-25 12:14 UTC (tag `026g-rev32`, `main` 93726bd). Shipped: #356 Upgrade window: loadout badges on the item and donor slots; #368 Patch 62: F11 hides the whole interface (match and lobby); no-UI battery mode spec; #397 Bandages: hands and legs full, pain, body and head 35 %; #400 New accounts start with a starter kit; #408 Onyx nerf: -60 % for 3 s, +1 s for each other Onyx; #414 Artefacts: the carrier sees his own glow in first person; #423 Onyx: -75 % when active; #422 Rooms: the create window opens with its saved settings, preloaded; #424 Lobby card: stats over their scale show their real value; #418 Kill feed: wall, ricochet and pain-shock icons after the weapon (patch 67). Without a server sha256 `a74d42e802ca8fd71217d1872ce9b9ab9666ecbb0f549f2c462b2f1ce4ba158b`, with `--server=skhid.link:1234` `2cdc466b6c4ab576115a9b12b5340996db4d82a51a2e3c81976c3fe0a669ba5a`. The ZIP: 7103036 bytes, sha256 `b2c9e19dde9b851e1ab6028cf64f6100dbb051f26b8cb26ff5b286481c50b8e8`; the server data: sha256 `db598bc52d34ea95552f8d26bd55c78892d976c55c6d4ea6115caca23ae48c5b`. Its content: `resources.db.patch_32` (53353663 bytes, sha256 `1c65af3eea6a4edd65d61f278405b061d3e98fd78e4bb990880461c3874779ba`) |
| Revision 33 | Released 2026-10-25 13:52 UTC (tag `026g-rev33`, `main` d4c60d1). Shipped: #436 Kill feed: a suicide row with the pain icon no longer empties the feed. Without a server sha256 `1f9caa52a72ab26ece2604f12f6a04982ab7c88ebc51670a6dc07d708dbeba2d`, with `--server=skhid.link:1234` `8de3a2cbfc966343a430344fa1b71c13f7300775f4ffe7cbacff969d36c1a501`. The ZIP: 7103036 bytes, sha256 `f3d43dbf94727d018997af5c778b922294e971416cf6eb358f40564108fdad01`; the server data: sha256 `38a5499906f7e74bcdd2689fab94e211b459d57c12c8efe6266e3cce6753bc68`. Its content: `resources.db.patch_33` (7634659 bytes, sha256 `e689f159a0a98528297f03a8f320b3d8af6803725811edd49e63cd498a16ef2e`) |
| Revision 34 | Released 2026-10-25 18:43 UTC (tag `026g-rev34`, `main` ce26883). Shipped: #443 SOCOM 16 nerf: damage 70 -> 60, armour piercing 45 -> 40, equipment level 15; #444 Patch 72: falls gain speed for the time they fell, not per step of a split tick; #367 Research: capture timers and the units' markers on the screen; #450 Reroll: every modification change costs the same; #440 Patch 70: baked camouflage textures kept across games, made once, held for the game; #453 Network help: clearer "no connection" errors in every language, VPN.txt, firewall script; #456 SVD at equipment level 15; #457 AGENTS.md: types and states (illegal states unrepresentable, parse don't validate); #458 Revert Research HUD markers (#367) for rev 34. Without a server sha256 `a9832c0c19a00eec6ddb1943451778088524eee250b9c5ce95a5f20c410fc0aa`, with `--server=skhid.link:1234` `e7d680c9fd72c439d66a833f5824fb87e417d89dc960aab335ab40a83a6d4061`. The ZIP: 7115226 bytes, sha256 `45ca6b342c7dd558723a571e05f03603a75fb95aa63d3683f442f20b100e8a37`; the server data: sha256 `228c7d34bcaf358636eab09c9ff6cb98b5abfeecfe720ab815f1bac5f9e92e95`. Its content: `resources.db.patch_34` (2072159 bytes, sha256 `4e791036d7aac333c4ecc9ea2104acc944d1e9d015fbc6b9e0216a8c7033190c`) |
| Revision 35 | Released 2026-10-26 15:08 UTC (tag `026g-rev35`, `main` 273fb02). Shipped: #459 Crash reporter: crash details even when the dump fails; #462 hud: keep a hidden minimap hidden when a match's map loads; #512 Kill feed: the ported weapons show their own icons (hud icons 53-68, combat_log_icon edit list); #518 Crash reporter: game logs in the game's code page are transcoded, not dropped; #475 Rust patches: the framework (workspace, hook ABI, bindings, types, panics and log, the equivalence gate, one example); #529 HUD: the view fades over the respawn countdown; #527 Rooms: a private room's owner arranges the teams and starts the match (1 v 0 too); #464 Ragdoll on death: patch 76 on the Rust framework, the solver and the Bodycam look; #538 Self-test: the hud's stage also holds the death fade (#529); #540 AGENTS.md: quick checks while iterating, the full run before pushing; #537 Blackout on main: a battery mode with no interface (patch 65 in Rust); #439 London: remove anomalies and use the editor's spawn placements. Without a server sha256 `9c72939fd8cbf423f572d7a443411505cc23739e6c958e67446634ad59db7b7c`, with `--server=skhid.link:1234` `ce94d1dc7685b5741b2e7c92afb7a69ac5db146f39074605c2b2d37c8c734195`. The ZIP: 7172000 bytes, sha256 `3ad570140b69e3efaa34197588c671ec6b08fd1701af1df4a9426221f8b936f4`; the server data: sha256 `123edb74791fd3a01efb178ed5857b29c2a9c3e3f4b8a6f73f4cdddcb8647965`. Its content: `resources.db.patch_35` (55727464 bytes, sha256 `886c41bb800c16007efb6cefda9cbf88a11bf1ca71b091c0a08737c84389a36f`) |
| Revision 36 | Released 2026-10-27 21:18 UTC (tag `026g-rev36`, `main` f4e1c28). Shipped: #556 Changelog: revision 35 for players; #558 release: ship and check the bots' data files (maps, routes table) with the release; #566 release: the bots' foliage file in the bot data list; #578 Bots at every equipment level, in the top players' kits; #569 Rooms: a private room has no max level; #599 Firewall script: in Russian, and it asks for administrator rights itself; #686 Fix Research markers and countdown layout using Rust; #689 Medicines: accurate card values, activation sweep and effect countdown in the quick slots, gray while pending. Without a server sha256 `a948d9635f2d8ba16682016c99634cb47badbd3b3cf7ec6c7a8d2f69f929d985`, with `--server=skhid.link:1234` `70c0abf574b2f10b3fd00d60a86f2591474225f9b234c97fab6a21b43ce12905`. The ZIP: 7176266 bytes, sha256 `1c35aa5395044c89d75bdd77cf05261c4266b7c22d65c613ffc47070efcf7ce9`; the server data: sha256 `66426bd0c8492c20417ef88661d522b9f4c937cbed252cba73f941de74946df1`. No content patch of its own |
| Revision 37 | Released 2026-10-28 18:37 UTC (tag `026g-rev37`, `main` b61e89c). Shipped: #691 Pay: target farming, cap PvE rewards, and retain solo bot replays; #692 Show enemy capture warnings in Research mode; #463 Patch 58: kit keys pick nothing if pressed before the kits came or in their first 300 ms; #694 Create public rooms on demand and fix queue transitions; #695 Remove editor vegetation data from the four supported ported maps; #696 Avoid downloading every patch again during releases. Without a server sha256 `b8d08857d6bd4aa8b2edad07b21ea8359eb3adf4b78da595a198b6d85381696f`, with `--server=skhid.link:1234` `5c5801af6080b197d9eb754cf1205bbe2745d46689d5ebbf6f7032142d15b7fd`. The ZIP: 7176336 bytes, sha256 `419ead320493e2be811098f56d53044541164681e1e72adb713f798dcd95690c`; the server data: sha256 `66e8799faf6f5e13bb35f5a839e466f3ba8ed97f33d97c7964800c51946c364c`. Its content: `resources.db.patch_37` (54905609 bytes, sha256 `9a0d0b7b9e8ffbdab755baee10cb6f5d481cf3d818dfb2f82a1cb4133cff1a95`) |
| Revision 38 | Released 2026-10-29 20:32 UTC (tag `026g-rev38`, `main` ff4fe0a). Shipped: #698 Changelog: revision 37 for players, including rewards and solo replays; #727 Add weapons wiki, recoil comparison and detailed game tooltips; #739 Shop: buy an item by dropping it on its slot; #721 Game languages: ten dictionaries as TSVs, Belarusian, Czech/Hungarian/Finnish/Serbian, Language in Settings; #741 Rust patches: typed raw handles, layout only in raw; #745 Weapon rolls: recoil and aim time take effect; chamber time on the card; #716 Flag of Serbia decal: red over blue over white; #746 Site: the wiki takes the calculator and the maps, and gets a modifiers page; #750 Equipment through 0.29: 84 pieces, balanced against native gear; #752 Weapons wiki: shots at their own moments, views hold at their last shot, no Next shot; #699 Detach selected helmets on fatal headshots; #754 Equipment: its texts in all ten languages (release 38 content build); #753 Weapons wiki: sideways kick at a degree a unit; smooth camera shake; #757 Wiki: Equipment, every armour piece with its protection, weight and bonuses; #755 Notes: what the 0.26g armour parameters do; #756 Headwear: the 0.29 helmets fly off on fatal headshots; the knit cap doesn't; #758 Wiki modifiers: Can roll leaves out what an item comes with; #760 Exoskeleton boots and gloves without their black areas (pack exo-gear@1); #763 Exo boots' lobby icons at the stock boots' angle (exo-gear@2); #762 Release: per-release item tables (equipment, weapons) in the record; #761 Wiki equipment: flying off only in the card's details; #759 Built-in bonuses at the second-strongest strength; exoskeleton suits buffed; #751 Carry and share artefacts with animated hand poses and death drops; #765 Match: an anomaly artefact pickup scores 15 (5 with full containers); #770 Equipment 0.29: no donor placeholder descriptions; #771 Equipment 0.29: German placeholder descriptions too; #773 Weapon card: chambering time shows only the new value; #774 Exoskeleton gloves keep their stock icons (exo-gear@3); #775 Equipment 0.29: no shader 0.26g lacks (Watchman gloves crash); #777 Artefact carry: H held, then a quick key, raises the artefact; #779 Artefact carry: H's up comes from the key handler (stuck carry key). Without a server sha256 `955e2208d3b05ddf117ffafc66cca041edb8093ad66c7ef1cfa764e05744032b`, with `--server=skhid.link:1234` `a9da4ad1428b8b6e55cf2ee12c879aecddf247b1cc589072ab9d8fc511608e78`. The ZIP: 7197600 bytes, sha256 `53d273e95594a50ae4a3c86afd2512930d9b0ce55afcebfb064c148c8e435708`; the server data: sha256 `e30f7b12cacbe4147745fb5af0cf95d43e816a74bb9d9f3b8022fa6bf7553c44`. Its content: `resources.db.patch_38` (390848411 bytes, sha256 `307cd527ac6cfaeb1085ba156f4d45f81308e8189def3c18ecb6d0e245850823`) |
| Revision 39 | Released 2026-10-30 17:44 UTC (tag `026g-rev39`, `main` e3c9a01). Shipped: #804 caddy26: plain TCP only (net.mptcp.enabled=0); #787 Launcher: the language is the game's, every language, kept in user.cfg; #783 Artefact carry: H's key states as the engine defines them; #790 Artefact carry: no gun falls from a carrier's death; #792 Late join: a loaded world puts its alive players into it (patch 82); #806 Equipment from 0.31a2 and 0.46c2: 35 of the owner's 38 picks (pack equipment-046@4); #825 Backpacks from 0.69: the Medic's bag and the Soldier's backpack (pack equipment-069@1), into main; #793 Rooms: the chosen room's card keeps one layout through the vote; #786 Release: build and stage before the go, then the maintenance and a quick swap; #789 Lobby: the kit's movement speed beside the weight; #828 Release: close four gaps found in releases 36-38; #831 Minimap: a late joiner's allies get the ally's icon; #832 Revert #792: the world load already inserts its players (patch 82 never acts); #829 Hud: the Double cylinder's quick-slot icon; #834 Wear the exoskeleton boots under full-length trousers; #781 Artefact carry: the held hand breathes and flexes its fingers; #835 Ragdoll: no headshot launch (exp_neg is 0 from 20); #764 Add breakable map lamps with the Rust patch framework; #838 Wiki icons: read the shop filters from FiltersWindow's list functions. Without a server sha256 `24e6ceb4c2e0897e18e89b7a7fe061e58be7c4dbee53a24967bc54c14f0a3e77`, with `--server=skhid.link:1234` `b0da71a57d786d2d2971bd3fe618ec25a877d68a049f6f08b6e9cca1345a70c9`. The ZIP: 7211382 bytes, sha256 `f1ff487017770366b8275e314dd78da33729ab41a3b370f205637c5443917f46`; the server data: sha256 `a19b64cef5a49374b0b0fce9189834c97c9547a63bb68ca0422800488c402f10`. Its content: `resources.db.patch_39` (355552277 bytes, sha256 `b1fde5c35b09764f8a1292ef3ece295251b975f0516acd73cd397649d6a93036`) |
| Revision 40 | Released 2026-10-31 19:04 UTC (tag `026g-rev40`, `main` 2a8e9d4). Shipped: #842 Shop filters: one table the lobby build and the wiki read; #843 Lamps: orient each shatter burst in a frame the game can build; #841 Rooms: drop the vote sentence from the room's bar; #845 Lobby: a right-click menu's Buy buys the item it was opened on; #852 Play that would queue offers the other bracket's room as Join does; #857 Tab map: names over the player icons while Alt is held (patch 82); #860 Tab list: Ctrl shows a cursor, and a row's menu sends a friend request (patch 86); #876 Rooms: members by Play stay after the match; the results stay up under room changes; #863 Settings: Hide hit markers, Hide player scores (exe patch 83); #862 Lobby: transient windows (History closes when anything else opens; PvP/bots list over Rooms); #879 Settings HUD group: "Hidden minimap" as "Hidden crosshair"; #878 Mute chat: two state-dependent entries in the lobby's player menu and the Tab list's row menu (patch 86); #880 World frame check: the match server and the game refuse a world no game could load (patch 87, crate world-frame); #895 Short scope slot label and stock scope names that fit the upgrade window; #884 Squads of two: Play and Join take the mate along, marked in the rooms; #881 Music: the menus' and maps' themes, 15 s past the start (patch 88, pack music@1); #851 STK2 outfits: the bandit's, the Novice's and the loner's pieces (packs stk2-bandit, stk2-novice, stk2-loner); #883 Patch 84: a bullet that hits a player stops the healing drug in use; #901 Blackout: show teammates' markers all match, not only on Tab; #882 Medicines: three coloured medkits, all five made from one table; #805 Rudnya (v0.69): 0.69d's Rudnya as map 204 and its battery and Research modes (216-218); #909 Launcher: read the installer's values without opening any key; #778 Lobby scene picked in a lobby window, the squad commander's in a squad, shown at once behind a fade (patch 81); patch 45 round 7; #776 Content: the 0.46c2 hangar and 0.69d tent-camp lobbies (lobby-hangar-046@7, lobby-camp-069@9); #802 STK2 bomb shelter lobby (lobby-stk2-bunker@4): relit warm, the whole shelter; the Bar dropped; #915 Lobby selection review: keep the lobby under the upgrade window, drop content-rev40; #899 Start Skhid without the updater; split the Defender exclusion from the network setup; #913 Lobby button: drawn at its box's size (it vanished in the game); #919 Rudnya (v0.69): ammo only at the bases; #916 Lobby packs: textures 0.26g already has drawn from its own files (hangar @9, camp @17); #920 Drops: no camouflage or decal the player already has. Without a server sha256 `c957be5a4b67e03e628cf0c2b8b7362943b8b238498947117a789b86a5d7c312`, with `--server=skhid.link:1234` `87e3c688db81c2da61ffd034f6319a59c50279df0a134fd5bc50206eadaf5687`. The ZIP: 7236315 bytes, sha256 `b7d2d029bd53e4166e983a9d3ac1f633dbd94f7eeb928b6c4bbb8498163a0583`; the server data: sha256 `141b4d3f1e61340ca863cf1082525c145630f244d216ff1092d8be78679eef20`. Its content: `resources.db.patch_40` (1151219934 bytes, sha256 `6c549e77a18d07d7226d460072ea940e3329f7fed3f07316e00abcd10a7011e8`) |
| Revision 41 | Released 2026-11-01 22:38 UTC (tag `026g-rev41`, `main` 958eaa8). Shipped: #921 Remove dead Rust code; #922 Remove stale docs, unused 0.100b tools and unused example files; #923 Remove the dead tutorial code from the lobby and hud movies; #924 Small audit fixes: Blackout in Matches, one on/off switch, one mask length, RUST_PATCHES; #926 Remove old notes and one-off audits; #946 Rudnya (v0.69): each base ammo crate refills its own team only; #991 Notes: the 0.26g renderer as a light bake needs it; #999 Login: ask for the nickname, not the e-mail; #983 Shop: a check mark on owned items, and a Hide owned box; #985 Rooms: rejoin the room's running match through the room after a relaunch; #982 Queue of a full room offers a loadout as Join does; #1000 Batteries: points for a battery's new progress toward its container (patch 92); #984 Lobby: buying an item owned asks first; only the inventory's right-click Buy skips it; #1002 Player vs Bots: drops roll at match level 7 at most, drop cards too; #893 Weapon kit, step A: the kit transport and a second decal on weapons (patch 68, Rust); #996 Patch 91: a weapon shown while aimed keeps its body; #1004 Upgrade window: a double click puts a camouflage, decal or scope in its slot; #1003 Shop: a consumable's buy starts at 30; #1009 Download mirrors: the game's archive and the patches from many addresses, resumed, logged; #990 build-content: files an earlier version of a pack left stay, listed; #1013 Setup scripts: English as well as Russian; the Defender setup puts back deleted files; #1017 release/test.sh: Ctrl-C tests signal a release.sh that can be interrupted; #1018 Crash dumps: referenced memory live, full memory for local tests; #939 Balance the sides by K/D at the match's equipment level; #1023 Battery points: progress paid at the delivery; found 5, delivery share 5; #1024 Patch 85: pick up a dead player's gun; #951 Patch 19's 0.29a3 weapons: melee k_damage 1.5, as every native weapon's; #1001 Content: 0.31a2's lower screen shake (shake-031-1); #1011 Content: HK416 and M4A1 kick nearer the AK-12 (recoil-hk416-m4a1-1); #1031 Revert #1011 (HK416/M4A1 recoil) for revision 41. Without a server sha256 `d17482fc54393068eb1aaf4a9476c0c4f7e38f636c4743731e76ddee3172352f`, with `--server=skhid.link:1234` `985acc388f212dcdc063a77ba9a80c1ff8929fba93acba9f84d1e61e208af2e7`. The ZIP: 7294307 bytes, sha256 `569832a70e9a3d694fca524fd2b7a8bb6b897f2f9b12e757c6198fc9fe6ebb82`; the server data: sha256 `618462254d8865cff465a99feca3a5501dad0974da7603ef72b00ac17427272e`. Its content: `resources.db.patch_41` (69553610 bytes, sha256 `8e12593edb9efb5037fc0a6769d319f50d0c674ee1a3486e1301977994005faf`) |
| Revision 42 | Released 2026-11-02 03:58 UTC (tag `026g-rev42`, `main` 92723ff). Shipped: #1026 Admin chat mute: a muted account's lines reach nobody, it is told why; #1037 Put #1011 (HK416/M4A1 recoil) back after revision 41; #1032 Weapon stats as a table (weapon-stats.tsv); cards written from the configs; #1041 Readers of content.tsv edit rows skip stats tables; #1044 Admin page: the level field's label says 0 to 100; #1028 Scaleform: the render thread's capture walk never reaches a queue being destroyed (patch 93); #1034 Weapon reload rolls: checked, they work as the card shows (notes + re-kit); #1046 Shotguns: Saiga-12 and Vepr-12 armour piercing 0.1 -> 0.3; #1043 Dead duplicate keys out of the item configs (dead-keys-1); #1048 A-545: damage 50 and 900 rounds a minute again; #1047 Stats tables: list rows, several files a row, entry selectors, key/value tables; #1033 Lobby: hold Alt to see a weapon's stats with kit and skills; #988 Room lobby: camp @18, no hard-edged ambient boxes at the ceiling; #1052 Site: serve every file of damage/ (Rudnya's render was not served); #1045 Patch 85: fix the rev41 late-join desync, simplify the pickup's ammo; #1049 Fit the rooms' Leave on Play in every language; #1050 re-kit: one name for the weapon states' get_weapon_lexeme; #1054 Home page: trimmed download steps, then a short FAQ; #1063 Check that a resync converges: world load+save round trip; #1040 Shop: smooth Hide owned tick, Hide owned beside Comparing items, no sort (always by level); #1061 Skhid-collect-logs.cmd: logs and the game folder's state in one ZIP to send; #1056 Bug-report Discord invite: discord.gg/QUmJg3gBhg; #1065 Ragdolls: rest on the bullet collision too (dropped guns no longer sink on Rudnya); #1055 Ammo and throwables as tables (ammo.tsv, throwables.tsv); #1066 Maps: the game's minimap by default, the render on the player's pick; #1067 Self-test ragdoll: the arena bounds the Rust statics; replayed calls allowed; #1062 Updater: a box per problem of the site's list, its title what failed; #1069 Home page: quote the launcher's new box titles; #1058 Artefacts as a table (artefacts.tsv); artefacts-1 goes; #1068 re-kit 0.26g: the weapon of a kill, a hit and a shot (research); #1059 Character and battery item as tables (character.tsv, battery.tsv); #1051 SR-3M 850 rounds a minute and +5 % movement; Vector armour piercing 0.3; #1030 Renderer study: 0.26g frame reference, light shader sources and PCSS prototype; #1070 MSBS: full damage to 35 m, 60 % from 70 m (was 20 / 50); #1073 Saiga-12 and Vepr-12: slugs take three, buckshot two only with every pellet; #1076 ASh-12: 425 rounds a minute (was 400); #1075 MP7: armour piercing 0.3 -> 0.35; #1077 Weapon pickup: a picked gun drops at death, and a drop lasts until that player's next death. Without a server sha256 `ad671509a013575bb87f74b34c2321a646dffe700348d87dce1632d4239d5cc6`, with `--server=skhid.link:1234` `f605fedc2d6d63d77d9bb15cdc3c57f1e98720b65171c2f5a7bd4604588530f6`. The ZIP: 7320290 bytes, sha256 `6622c83eec1d2000ba7dff982704a1a9b802decc80555419c2963a3c83adfe7b`; the server data: sha256 `2471c8519a179e451bc5d03f0ece53bd487b0460fa44c3deecadb4e27fed585c`. Its content: `resources.db.patch_42` (55384400 bytes, sha256 `442f376d154da3455c59ced8e7ef6470c07065ec3fb819c11d6c841d1c047872`) |
| Revision 43 | Released 2026-11-02 19:46 UTC (tag `026g-rev43`, `main` d6e046a). Shipped: #1071 Game modes as a table (modes.tsv); battery-respawn-1 goes; #1074 Modifications and defects as tables; weapon-rolls-1 goes; #1072 Maps' rules as a table (maps.tsv), one value a level; game changes 3-5, 10; #1064 Rooms: one table for the room settings (rooms.tsv, read by srp); #1084 PKP: recoil power 1 -> 0.85 (kicks a little less); #1082 Rooms: the vote's third card is always Blackout; #1096 Pickup: the drop's gun is its copy, from the death to the drop's end; #1080 Lobby: a kit slot's card stays that slot's item after a swap; #1085 Armour as a table (armor.tsv); five edit lists go; #1099 SOCOM 16: 330 rounds a minute (was 300); #1097 Saiga-12 / Vepr-12 buckshot x0.14 -> x0.15; Saiga-12 magazine 5 -> 6; #1101 Saiga-12 descriptions: drop the magazine's round count; #1102 Blackout: show the use prompt and its progress; #1086 Medicines as a table (medicines.tsv); #1103 Military Medkit: 2 s to activate, its heal 1 s as before; #1104 Medicines: one source for their numbers; #1108 New accounts: the grant in one table, the Novice's backpack on the back; #949 Weapons batch 1 from 0.31a2: OTs-14 Groza, FN SCAR-H, VHS-2, FN Minimi (pack weapons-031@1); #948 Weapons from 0.46c2: MP5, SVU, L85A2, Fort-401, Jackhammer and five pistols (packs weapons-046, weapons-046-camo); #947 Weapons from 0.69d0: AKMSU, FAMAS, G3SG/1, Mauser M.712, KS-23M, PPSH-41 "Drum" (pack weapons-069@1); #989 Tactical reload for the live one-clip guns from 0.29a3's clips (pack tactical-clips-029@1); #995 Tactical reload for the one-clip guns 0.29a3 lacks, from 0.69d0's clips (pack tactical-clips-069@1); #993 PKP Pecheneg: 0.69d0's animations (pack pkp-animations-069@1); #1117 Fix replay crash from live-client ragdoll lookups; #1118 Keep autobuy enabled across refill item refreshes; #1120 Balance imported weapons against Zubr +8 with distinct roles; #1113 Items as a table (items.tsv): golden and premium items are ordinary rows; #1115 Shop rules as a table (shop.tsv); one price, the item's base_cost; #1114 Golden weapons in the weapon table; golden-weapons-1 goes; #1122 Fix pickup state leaking between matches and causing resyncs; #1128 Fix Autobuy turning itself off when enabled. Without a server sha256 `4f3ffe97d4e3240cc87dafd84b4ea8871a3a047b829ff9d90efbcb4e761b9854`, with `--server=skhid.link:1234` `bdca89c64438b697860a89a97e954e396a2033e316b7ea7fd8d78041d3a0f62e`. The ZIP: 7324486 bytes, sha256 `c0cf6d181153f17d949da268fed33d729508f181a13251b62cfa6ead67ccb2d4`; the server data: sha256 `e130ac0d77f5c47946cfa774ab7e93e8aea99ba7c384b668608ebceb74377345`. Its content: `resources.db.patch_43` (888993912 bytes, sha256 `73d0efd06891daee682b0cdb07ce3cdbd16a611113f9c38bb5f69bc232b713f9`) |
| Revision 44 | Released 2026-11-03 06:36 UTC (tag `026g-rev44`, `main` 2881900). Shipped: #1130 Publish revision 43 patch notes; #1132 Render new weapon icons in retail 0.26 side profile; #1134 Fix STK2 clothing fits and reject boot-class mismatches; #1137 Fix AKMSU magazine and PPSh drum icon poses. Without a server sha256 `d5f1890ccbe2f27d4217bd9b172c800f49ec0e93273ebde282aaa141335b5d85`, with `--server=skhid.link:1234` `0f3e3ab4c637a743777b496d43c87014bb8048265be8bab712b7619c113c5622`. The ZIP: 7324641 bytes, sha256 `f5cb33d42148b61e96fa5dc002721da2739694a6250334a89800a6b83d6a2e18`; the server data: sha256 `93f71f699ca9706adca6a11ed44b743a6e65ab62deec6b2bd249c8003a0dc86e`. Its content: `resources.db.patch_44` (50452990 bytes, sha256 `6d3dd4a32909583bbcb38014f74ce54134e47da8ee22a98d4a3429cf2368fffa`) |
| Revision 45 | Released 2026-11-03 20:12 UTC (tag `026g-rev45`, `main` 8d6ae11). Shipped: #1144 Publish revision 44 patch notes; #1145 Preserve retail brightness in new weapon icons; #1150 Require modern WoW64 in the Linux launcher; #1151 Restore the Novice hood's original neckline; #1152 Simplify the Linux launcher and remove executable patching; #1153 Give SCAR-H AP-only 20-round ammunition; #1160 Install Wine Gecko silently for the Linux launcher; #1161 Store Linux game settings in the XDG config directory; #1158 Linux: finish ntsync setup before starting Wine; #1163 Fix orange and yellow medkit pain-healing totals; #1173 Set explicit reload timings and align tactical reload stats; #1175 Explain Blackout in System chat for players' first three matches; #1177 Add medical skills and shared Larkspur effects. Without a server sha256 `1cd1c4f6bbbd1cd3846772046f57aa82401b17f8d2820af70c4059eb6842e7fd`, with `--server=skhid.link:1234` `20262b562d2ed25cbf171e05121e04c33ca1f6d9732b67d3c7e4e0b299947f83`. The ZIP: 7327134 bytes, sha256 `676ed7decb71d48c077f049634cf8b4800ab597f2d950327f9e626322d7f9e9f`; the server data: sha256 `3ca182115b464cc3a2edd184c3a5d8461406a50173851ea9ee4d8de0a17bee7c`. Its content: `resources.db.patch_45` (116398844 bytes, sha256 `fc11460688e72f06faa5ea8f4a12b1858e7ebc467353b2e374eff3f348d5de91`) |
| Revision 46 | Released 2026-11-04 08:49 UTC (tag `026g-rev46`, `main` 74145dc). Shipped: #1179 Publish revision 45 patch notes; #1191 Fix Medic activation, booster limits and mode notices; #1154 Fix bullet lifetime disagreement after snapshot loads; #1192 Fix floating-point tails in weapon stat tooltips; #1193 Fix battery marker state updates while hidden; #1194 Keep hit markers visible when the crosshair is hidden; #1157 Stop resync retries from repeatedly adding the clock margin; #1195 Balance VSS capacity and falloff; shorten FAMAS reloads; #1196 New accounts: AK-74N and Remington 700 kits; the AKM, AKMSU and 10 stash maps; #1197 Vostok v0.11: the v0.26g spawn layout; #1198 Mode notice: draw its text with the countdown's embedded font. Without a server sha256 `9bb4da0db033cfc8f626d786810233047dd75268ba1682ec1ad71672f30af654`, with `--server=skhid.link:1234` `3b16fef66bdab98e7362f700b03b1358518983751b69281a0286f98c1ad3a9db`. The ZIP: 7327337 bytes, sha256 `19d4b1712717173d46c15580a9f199f5af79d27069bb3ef10af3a642335a2868`; the server data: sha256 `454f6da3b1988707f12f5fa99bbe11ae321312832b1fc07407d2b93934321219`. Its content: `resources.db.patch_46` (90159592 bytes, sha256 `a9de61802f49b8442f6c6281dbdcb5fba5ff4e312089a72d8a1b065d4cccd792`) |
| Revision 47 | Released 2026-11-04 10:11 UTC (tag `026g-rev47`, `main` f0c5c6d). Shipped: #1201 Mode notice: the countdown's whole text format, its bold cut included; #1202 Match drop: always a drop card's roll, whole; #1203 Team Deathmatch: a kill scores three times; #1204 Mode notice: 10 seconds after play starts. Without a server sha256 `85b63686ae86b3b1dbdbf988f57dcfd79346861ff8f9cda20da99a9cc982f7e5`, with `--server=skhid.link:1234` `81c1ba5284232dca9116376f8bdb0e5986a8a19b2a305fd7e14b8be740f2a227`. The ZIP: 7327438 bytes, sha256 `35716be522ec19386af819df7b729259ddae83248bf1dae0d108093ef00cd57a`; the server data: sha256 `89e4ae95be6e9136a943e406fd64f39b0caf5bfe8804d3c945ec14062c3ee53e`. Its content: `resources.db.patch_47` (7729141 bytes, sha256 `006ac2fbe30d8f0dad044b44a641bed88b1f70674593d4671d3358625940bcdd`) |
| Revision 48 | Released 2026-11-04 21:29 UTC (tag `026g-rev48`, `main` 9fb2913). Shipped: #1206 Drops: never a camouflage or decal the player has. Without a server sha256 `8761786b4f994a6e7e2fea86cefbc90a5394251cbd06de487d2fb44327268d41`, with `--server=skhid.link:1234` `b4c3fc52127f3551a7d87e2090c3c49d51082b1e12ff03fec5105ca233da355d`. The ZIP: 7327433 bytes, sha256 `d3f0567bb2016151757d23682e84281fe836c609907fbe08519ee28768f37406`; the server data: sha256 `89e4ae95be6e9136a943e406fd64f39b0caf5bfe8804d3c945ec14062c3ee53e`. No content patch of its own |
| Revision 49 | Released 2026-11-05 09:40 UTC (tag `026g-rev49`, `main` 68d3a70). Shipped: #1240 Linux launcher: use Wine's Wayland driver under xwayland-satellite; #1243 Blackout: a mode of its own maps; type the configs' modes; #1238 Research: never read a departed place's player; #1242 Results screen: a NULL map name reads as ""; #1231 Lobby: hold Alt to see a medicine's numbers after the medical skills; #1245 Patch 95: log the animation pair the registry has no id for (rev47 crash at 0x1F18C8); #1253 Patch 99: a world takes no player input whose rotation no client makes (0.27d's "input is invalid"); #1257 Patch 102: a side mouse button is no left click in the menus; #1255 Expect starter kit level 7 in the bot-match end-to-end test; #1270 srp-recording-to-sur: read the recording's dictionary; keep chosen key frames; #1256 Patch 101: a footstep first made by a re-simulation is heard (random step drop-outs); #1258 Patch 100: the sound follows the audio output device (B43); #1247 Patch 96: shots stay audible under heavy fire; #1265 Ported guns: other players' shots heard to 200-240 m (pack weapons-reverb-layers@1); #1248 Hash worlds up to 0xF000 bytes; history item sections grow on the heap (patch 98); #1254 Match server: skip a resync whose game already agrees; capture both worlds at a split's first tick; #1249 Crash dumps: full memory on SKHID_CRASH_DUMP=full, not a build feature; #1260 Crash report: the patch log's tail in crash.txt and the ZIP; the time in UTC; #1261 Crash report: the match and the last 1024 notable events (breadcrumbs in the arena's state); #1264 Crash report: what the game was reading when a load crashed (player and stream offset); #1267 Crash dialog: with SKHID_CRASH_DUMP=full, send the report and keep the .dmp; Copy fits one Discord message; #1266 Player log tools: the crash ZIPs' text in the collected logs; the crash files' labels on Linux; #1259 Server logs: one size-rotated file per server in the data volume; #1246 Weapon pickup: every client installs the recipe's gun (rev47 affects_count crash); #1273 Weapon pickup: a player can take its own drop; #1275 Animation ids: the cause of the 0x1F18C8 / 0x3B336C crashes (docs); #1286 Ammo cards: bullet speed, range and pellets, in the weapon card's rows; #1281 Linux: install the font Calibri into the Wine prefix; #1276 An RGD-5 takes two pocket units; #1289 Note the one-off RGD-5 pocket reset at release; #1290 Grenades: CCD sweeps a sphere inside the capsule, no more falling under the ground (patch 105); #1288 Settings: Names on map (Tab map names without Alt); #1296 Groza: less damage (0.34) and a harder upward kick; #1292 Groza: 0.31a2's own aim locator (weapons-031@13); #1293 Collimators: the 9A-91's Cobra dot at the screen's centre; #1200 Publish the players' notes of revisions 46, 47 and 48; #1155 Preserve battery taker statistics across snapshot loads; #1299 Remove the two unlearnable physical skills; Packrat to column 4; #1301 Pre-release fixes for revision 49; #1295 Wiki: Skills, every skill tree as the lobby draws it; #1302 Chat text follows the keyboard layout under Wine (patch 107). Without a server sha256 `b29b7897dd4aecda02eba07879bc4405d59b64ad9fd3596cdb30509107d8c86d`, with `--server=skhid.link:1234` `d6d05e896f9788556b97458469689976462a6c1d8479b1d0213105e4fbedac17`. The ZIP: 7349372 bytes, sha256 `528559910913770cc8c28555144fb7c7d5b18b570f0758aee4948834804ec97c`; the server data: sha256 `728548761e040ff6c3ba4ceda00a545c167365c08f19c049413761de058a7866`. Its content: `resources.db.patch_49` (78724421 bytes, sha256 `2b61de5e2953072eb95c9665ae21921d2d4f57f51ea825f3adcc20f99b78b3ab`) |
| Revision 50 | Released 2026-11-05 19:51 UTC (tag `026g-rev50`, `main` 897258a). Shipped: #1308 Lobby: only a buy started in the shop asks about an item owned already; #1311 Grenade and trap cards, with Alt after skills; #1312 Artifact-master: artefacts recharge 20% faster (built-in bonus 1310); #1268 Medical tree retune: combo skills, fewer ranks, tier-5 either/or; #1315 Regeneration booster: regenerates to full health, starts 2 s sooner; #1313 Blackout: Tab no longer stops a held Use (artefact search, refill); #1316 Gun-stock hits to the hand kill (patch 108); #1330 Patch 110: keys the desktop moves are moved in the game under Wine's Wayland driver; #1283 Test bullet hits at the crossing millisecond, not the 50 ms grid; #1323 Opt-in Vulkan renderer (DXVK) for Windows players; #1326 Force Protein: gun-stock kills by its carrier send the ragdoll flying (visual); #1338 Ragdoll: no travel cap, a thrown body flies on until friction stops it; #1334 Calculator: a wall in front of the target; #1339 Login and main menu: closing a message gives the focus back (Esc, close, Enter signs in); #1341 Renderer list: open under its box, and the restart hint; #1331 Patch 70 (bake_cache) in Rust; #1343 Lobby: held Alt, Bear Arms shows a cancelled movement penalty; #1342 Calculator: the formula as numbered steps with this shot's numbers; #1347 Rooms: private rooms with bots; #1328 Mouse look: "Lock vertical sensitivity": 16:9's look at every window when locked, 1:1 when unlocked (patch 110); #1348 VPN.txt: zapret settings and AmneziaVPN's white-list mode; #1349 hud-options harness: Controls part passes again; mouse sliders at their borders; #1346 Calculator: the glass wall is just Glass; #1340 Weapon card: Pierces, the best round per stat, shotguns by kind; #1350 tools/check: run only the checks a change affects, cached by their inputs. Without a server sha256 `c787458848ead38a576d0d4cfb459f7671e32a0296b10d3389d9acf4f7362b18`, with `--server=skhid.link:1234` `e280d52c8323a58880c4b08341d7b0c701b32f00c05f84d33960896732a2436e`. The ZIP: 16772952 bytes, sha256 `d9d6df1923cd28b9ffb5c9f0882dbbaf56dc8a5b40485a211e63d00a45d03348`; the server data: sha256 `d565c500eda083a7fdfc28f68f2d309336af6f804ebbcc68f7595d9fa819ccf2`. Its content: `resources.db.patch_50` (78271648 bytes, sha256 `54b08986b12559260b02550e4e2dd4788ac3ab5d6ecf838de99ffe379f6192d2`) |
| Revision 51 | Released 2026-11-07 20:47 UTC (tag `026g-rev51`, `main` 1a93e40). Shipped: #1351 web-server tests: give the stock account the silver the admin takes; #1355 build-content: cache unchanged steps (no change 54 s, lobby change 112 s, was 424 s); #1359 DXVK on Windows: bind the game's dxgi, d3d11 and d3d9 to DXVK's DLLs; #1358 release.sh: swap as soon as no match has run for 30 s; #1354 Lock vertical sensitivity: Apply keeps an unlock; the greyed slider follows set values; #1363 Patch 108: a gun-stock hit kills wherever it lands; #1368 Trap 0.55 a foot; the painkiller's pain protection covers it; #1369 Take off what a skill opened when the skills change; #1372 Patch 113: kits and cursor start over at each match; the main menu covers the hud's cursor; #1370 Item search: "+" words for levels, factions and bonuses; #1373 Everyone at level 15's last point; new accounts with five skills; #1388 release/moderate: watch registrations and sign-ins, ban, mute, close sign-ups; #1380 VSSK rifles: Vychlop gets aiming time -10 %, Dusk reload +15 % as their one built-in; #1389 Boosters: every built-in bonus shows gold on the card; #1390 Lobby: held Alt, medicine cards show Numb Legs, Unflinching, Concentration and Take Cover; #1375 Modification window: the item's card is the inventory's, at its size; #1376 PPSh-41 Drum: seat the drum in the magazine well (weapons-069@15); #1391 SVU: its iron sights raised, its eye on them (weapons-046@13); #1382 Item search follow-up: Shift+= types +, penalties are no bonus, bonus words by type; #1360 Equipment 046@9: four new pieces; the NVD as open goggles; the Sniper set at level 11 and the Veles set at level 13 (the owner's numbers); #1364 Equipment 069@5: the Snow-20 set (the level-11 Sniper's twin) and the Delta mask; #1393 Drop one-off checks of shipped changes; #1397 One Ruffle runner for the movies' harnesses; #1399 Release tests: the early swap's 30 s scale with the test's minute; #1400 build-content: read the pierce lines' files only when a list asks for one; #1402 Medical skills' texts in the language TSVs; #1395 Release: build the server image here, load it on the host; #1408 Wiki weapons: choose the round; #1412 release/moderate: reset-password, watch, give, money, fuzzy who; #1367 Graphics: Vulkan options (frame limit, overlay, low latency, tear-free, dedicated GPU); FOV to Gameplay; #1398 Fix the artefact-carry and language-option harnesses; #1407 Self-test: fix the four stale exe-patch checks (lohook dispatch, patch 96 exits, artefacts, configs.start chain); #1414 Self-test: derive the pinned checks from the declarations, run it at a release; #1415 build-content: packs keyed by the movies they edit, lamps cached, a quick build by default (--full for releases); #1180 [Packet safety v2 1/11] Shared message parsers (inert); #1434 World checks: take the worlds the game writes for a NaN player and a shooter who left; #1458 Read uploaded worlds as typed views, every field held to what the game writes; #1423 World check cost: a bench over recorded matches, sorted compatibility pairs; #1421 Packet safety v2: catch a world check that is wrong before a release, and loudly in a match; #1463 check_bench: check with the server's Roster (main does not compile); #1461 Patch 116: srp's ban reasons and the ban's end on the sign-in screen; #1466 Notes: what players' games send each other, and how it is checked; #1468 match-server: fall back to the games' own check for a kind in doubt (temporary); #1464 Send every kit to the match with its pockets packed (crash of match 0x55809714); #1467 Patch 117: a presenter ignores an event for an effect it holds no entry of (rev50 crash 2026-11-06); #1471 test(srp): fix stale v026g_web assertions; #1474 Sell the rank and faction badges in the shop; #1469 Patch 117: a character controller's step never leaves its position non-finite; #1470 tools/check: world-check and world-drift over a private world corpus; #1475 AGENTS.md: the world format and its check; #1476 World check: no NaN in a player's speed, last position or a bullet's origin (after patch 117 is live); #1477 Results screen: a map is always usable, bought on click, its item shown again; #1478 Renumber controller_position to patch 118; #1479 Lobby build: drop RESULT_SHA256; #1480 Lobby: the match pop-up over the room window, gone at the next press; #1481 simulation_changes: controller position fix is exe patch 118; #1486 Rooms: four ready Play waiters open another room (was six); #1485 Read the refusals' clock from GetTickCount, not GetCurrentProcessId; #1487 Do not count invalid inputs of a world out of step toward removal; #1490 Input safety: 100 invalid inputs in step remove a sender (was 8); #1492 match-server: never relay a refused world; give every waiting game an end; #1493 Rooms: say why a match can't take a joiner when it has no world (J;-1;8); #1494 Rooms: J;-1;8 tells the member it joins the next match; #1495 Patch 119: a kicked game goes back to the lobby as a lost connection does; #1392 Artefact skill tree: the fifth tab, its eleven skills and Forest Protection's glow; #1489 Receipts: one per event, none dropped for time; #1482 World load receipts: admit on Loaded, answer each refusal once, no receipt timer; #1498 simulation_changes: restore the separator before the patch 118 clause; #1499 Refused worlds: count only a game's own refusals; end a match with no first world by events; #1500 Receipts: number refusals per connection, a waiting slot per kind; #1501 Patch 120: a match its game never played closes too (kick/timeout/lost link while loading). Without a server sha256 `e3535b4de5d1e15d448dbb8f7cbdcc46edfa95800b4854bfb7aa22ea50b818ba`, with `--server=skhid.link:1234` `8119f24cb6f1b04b70c77ceccb8c64e6f29f0b1766b97a5615eb69d2f567eceb`. The ZIP: 16825683 bytes, sha256 `f099cafcc4a772fd0dd6257e680e934631bd6edb15335ab19ac3a9bb2a7b0dc0`; the server data: sha256 `58e09e73440042dc90a51c1fd4232eb20585e52b3d278edf1fcff8e592aba10c`. Its content: `resources.db.patch_51` (272668357 bytes, sha256 `55051281da0cd73bf3dcb95e7333625b9c2c43fb518f3970e57de8deeda8e928`) |
| Revision 52 | Released 2026-11-07 21:40 UTC (tag `026g-rev52`, `main` 13d1b71). Shipped: #1505 Release: exe self-test beside step 2, on every core; --no-selftest; #1506 Patch 109: fix the crash at a rollback over a Keeper's respawn into another kit. Without a server sha256 `4458593de9f834f12cfc31a5f60a7116c5fa18d47bb9e513e7f07b57cd7677de`, with `--server=skhid.link:1234` `2235be3c078695b1f4d9709ce9a498506c796d6158a3faf38be5b378bb7d5ca4`. The ZIP: 16825944 bytes, sha256 `a306cb24db938fcbcb772c6f37405443ffb442e0f61242e9c92ac74a347eae02`; the server data: sha256 `58e09e73440042dc90a51c1fd4232eb20585e52b3d278edf1fcff8e592aba10c`. No content patch of its own |
| Revision 53 | Released 2026-11-07 23:16 UTC (tag `026g-rev53`, `main` 164c311). Shipped: #1510 Patch 109: every kit's artefact slots made the world's at each world load (rev52's start crash); #1509 Cascade: every kind's activation shared (Medic's path); Resonance 9 m, Cascade 6 m. Without a server sha256 `a048ccb2671290e9bc670e792ce8217cce05779f7803265c031a7b0025b4edef`, with `--server=skhid.link:1234` `ab49f5483701c2197e2e5542a9cd427a5c01c8113a610439c2394962e3cfae9e`. The ZIP: 16833325 bytes, sha256 `92dd2e8987a14d5f34432f7d8df0b7b77b7e88ee79ea721aa6e3a777f7e6ab5c`; the server data: sha256 `d9330961e00975ec1b91baefaf97554acd8877dd0c612718318f2b4d62e2564c`. Its content: `resources.db.patch_53` (3149249 bytes, sha256 `83b504298fd2fca957b881724d4bcd9d3d48e0ba88e69b8b6dd6f1cf5d04be28`) |
| Revision 54 | Released 2026-11-09 16:06 UTC (tag `026g-rev54`, `main` f12d76c). Shipped: #1457 feat(client): macOS support; #1526 Wiki skills: levels, their formula and a graph; #1528 Wiki: no footer, the header is enough; #1527 Wiki: quests page; #1530 Content: ten more 0.69d decals (pack decals-069d@2); #1536 Content: the "Alpha" Squad badge costs 10,000,000 silver; #1520 New accounts: the Keeper set in preset 2 (AK-12, Saiga-12); premium bonuses +20 % / +50 %; #1548 Patch 113: never take the hud's cursor movie off a scene twice (crash at exe+0x14EE8D); #1542 Local launcher: refuse an exe older than the server takes; #1549 Lobby: Esc over the results after a match closes them, not the game's menu; #1523 Silver only: remove gold from the game; #1551 Patch 83: a DXVK fullscreen window DXGI refuses becomes a popup (Vulkan on AMD); #1550 Patch 113: the main menu gives up an awaited key before it closes (a latent crash at exe+0x14EE8D); #1472 fix(updater): report progress while extracting; #1539 Nerf the SCAR-H, vz.58 and VSK-94; #1517 SV-1367 Dusk: base rarity 0, so it can craft and roll modifications; #1502 Keeper of the Artifacts: Onyx rare (48/48/4); #1518 Delta mask and NVD armour 5, NVD sway -10 %, Sniper vest pocket back; #1557 Dev shell: share one sccache across worktrees; #1519 Give the VKS Vychlop weight -15% instead of aiming speed; #1558 Hold every kit to its layout: pockets, pocket size, second weapon; #1556 Patch 124: resources helper arena 32 MiB, render arena 320 MiB by default; #1560 Artefact tree: Forest Protection and Keeper of the Artifacts go together; #1473 fix(client): Linux Calibri from a pinned mirror; #1562 Concentration: sway -5% a rank while the painkiller is active; #1563 Wiki skills: how many players took each skill; #1561 No premium account: its half again is everyone's pay; #1565 Skills: seven stock skills and Quick Hands take 3 ranks, each worth more; #1540 fix(harness): measure text with the movie's fonts; #1566 Wiki skills: plan a build by clicking skills; #1569 Patch 128: engine threads get 2 MiB stacks, not 8; #1567 Sides: strong players dealt evenly, at the start and on late joins; #1564 Patch 126: the game reports its memory headroom to the match server; #1570 Refuse a hit effect with a non-zero root-emitter registry index; #1571 Token backpack back at level 10; #1516 Token backpack: pocket capacity +1 beside its artefact container; #1491 Use: Rust detect_usable_object; a usable battery beats a dropped gun; #1568 Patch 127: a memory profiler of the engine's arenas (SKHID_MEMORY_PROFILE=on); #1572 Make the 0.21d Radar's electric anomalies hit the legs only; #1574 Use scan: deep review follow-ups; #1573 Patch 129: the multithreaded arena is at least 1024 MiB; #1579 release: the swap check reads the new srp26's whole log. Without a server sha256 `99596d9be4c8777bdd833bbcf20265150c27d0939ccf886319bce4e51955fcd3`, with `--server=skhid.link:1234` `7e534b8de1a5bfc671a054d1d3c6ceb9824937af73b941e0906bc0c6fa58aa33`. The ZIP: 16852379 bytes, sha256 `3514528737a7a5045fbaa01693cb01add74b6391b82fb9ecddcc473d101c3409`; the server data: sha256 `1b74758ae799ad13737258de9b83b1fea50888000341e53f56a51c8c9c55e64f`. Its content: `resources.db.patch_54` (73593265 bytes, sha256 `8314c83d46f7813d8f2d45620add72179b3f0aa1c956192ac1ec8c2974bcbbfa`) |
| Revision 55 | Released 2026-11-10 15:43 UTC (tag `026g-rev55`, `main` 15b7920). Shipped: #1585 re-kit 0.26g: names of the hot functions in the rev54 FPS profiles; #1598 World frame: seal the animation times-table under-read (op-0 and duration pops); #1336 Patch 121 (bake_async): the camouflage/decal bake does not wait for the GPU; #1595 Patch 70: baked textures kept across releases and starts, the CRC-32 folded; #1594 Hud: per-frame Scaleform work only on change; #1592 Cut per-frame work of patches 76, 78, 85 and 94; #1587 Make patch 109's artefact-skill hooks cheap; #1589 Patch 134: shader constants cost the render thread less, the same bytes on the GPU; #1593 Patch 137: texture streaming's per-frame bookkeeping in Rust; #1590 Patch 136: the animation's sin, cos, atan2 and knot search, faster and the same; #1591 Patch log: one kept handle, repeats counted, rotation; rollback lines once; #1582 Lobby top bar: lay it out over wide screens without stretching it; #1596 Patch 83: Vulkan drivers and layers of DXVK's GPU only, no AMD heap, the VRAM probe's driver let go; #1600 Login: the background picture covers wide screens; #1601 Lobby: a put fills the pocket, and a full pocket stays full; #1603 Lobby top bar: the level-100 star sits on the level badge's place, without its ring; #1604 Alt on armour: isolation with Resistance; #1605 Lobby: no Autobuy box (autobuy always on), the Regeneration box beside Speed and Weight; #1607 Profiler: the managed arena by resource class, Scaleform's heaps by name. Without a server sha256 `00227e55a392f9cede5113b9516ca4f11d415065259fc6297a3b40eda23d0d05`, with `--server=skhid.link:1234` `9dd3aef2d8f163cbfe88dfdd3e3b8d2542bf03dc4d3a1a07d0cd3b29f3b38a5c`. The ZIP: 16881305 bytes, sha256 `56e05495525b7b7962735a92432d4f8232b99e87022c11e7dc38d39ddf701bc7`; the server data: sha256 `7d875086cb88e7dae20028f3851013869cd4b9c148f39a807d6c1b5ff4e5ec1f`. No content patch of its own |
| Revision 56 | Released 2026-11-11 21:59 UTC (tag `026g-rev56`, `main` fd07ab5). Shipped: #1611 Replays: take the mode's config from the game data; #1612 Sign-in: srp's own cipher in place of TLS (patch 139); #1614 Replays: a late place's install is looked for from its prepare; #1617 Module report (patch 125): loaded DLLs and overlay windows, logged by the match server; #1619 DXVK: one AMD driver when a stale one loads too (patch 83); #1621 Lobby: Regeneration, Speed and Weight boxes evenly across the panel, equal side padding in each; #1616 Replays: one end record in the body, so a seek plays to its target; #1597 Patch 135: a replay shows the enemies: red dots, markers and names with Alt; #1620 Patch 140: a replay's keys, one row a player, a followed player followed again; #1613 PPSh-41 Drum: the drum straight in the magazine well (weapons-069@16); #1622 Weapon camouflage: the gun keeps its own relief, not the cloth's weave; #1577 Patch 133: console command `where` prints the camera's place and look; #1624 SR-3M magazine 30; #1625 SR-3M magazine 30 in weapon-stats.tsv; #1623 Blackout: Tab shows the player list (names only, no scores); Tab no longer stops the player; #357 Team voice chat with shared Rust hooks and a versioned DLL ABI; #1626 Music: a map's theme starts with its loading, not with the loaded map; #1627 Patch 125: look at the windows over the game each minute of a match; #1629 Music: 0.5 s fade-out when another track follows; #1628 Cascade: teammates reached at activation keep the active to its end; #1632 srp's image: copy client-voice, a member of the workspace. Without a server sha256 `1093e8d99efe4a6262c8804e9c0c6ad32a5a2301f844018e1fcbab2959465a14`, with `--server=skhid.link:1234` `44f7456fde7c5bc094c26076128eee43e3865258788d07e7cb5202a75d908c52`. The ZIP: 17288001 bytes, sha256 `a0fc8a679510fed348e0deb6c7ecd41495bfb070769733fbc6ea38ae0d2b5177`; the server data: sha256 `cfb7aa61eede8af5ae5ec26e4b8a7350a17bff6eed4873362019227399a61446`. Its content: `resources.db.patch_56` (62135527 bytes, sha256 `0d325906343e399a15fe8a75ee3e8b85cc737beac11ac9230f541b250ea3b7b5`) |
| Revision 57 | Released 2026-11-13 03:04 UTC (tag `026g-rev57`, `main` cd52009). Shipped: #1652 Lobby chat tab: raise a covered chat window, hide one on top; #1653 Lobby: a press in the inventory puts the chat windows under it; #1672 Fix v0.11 Radar tire streaming and terrain rendering; #1683 Open .sur files with Skhid and explain missing replay errors; #1685 Report executable hashes and collect verified files over match connections; #1029 Anti-AFK: kick idle players and apply daily bans; #1690 Restore Vostok anomalies, add Research and spread battery spawns; #1693 Refresh stale world corpus and repair native validation tooling; #1701 Enforce unique nicknames and reject Cyrillic lookalikes; #1704 Add live nickname renames to the admin panel and moderation script; #1705 Store player reports and praise instead of returning database errors; #1715 Players' weapon requests: Ash-12, 9A-91, SR-2M, PP-2000, MP7 buffs; H&K 416 and M4A1 side kick; #1711 Cascade shares Onyx II and Larkspur II; #1719 Calculator: recovery with every bonus, each one a toggle, in any mix; #1713 Rename shared nicknames in schema step 8 so srp starts on an existing database; #1708 Anti-AFK: SRP_ANTI_AFK=0 turns it off; #1718 Do not collect the release's own executable; #1722 Patch 125: the size and SHA-256 of an over window's exe file; #1721 Calculator: item tiles say what they do on hover; Forest Protection on the target; #1732 Add Free for All with solo spawns, kill standings and winner-only rating; #1724 Sign-up: a taken name gets the account id after it instead of a refusal; #1725 Distance detail docs: Maximum does not turn texture streaming off; #1738 Rooms: the vote's third card is a free-for-all, Blackout back in the pool; #1739 Patch 125: an exe file is asked its size before it is read; #1744 Add FFA to STALKER maps and contain Training Camp in the crater; #1740 Weapon camouflage: baked files named by a hash of their name; #1741 Free for All has no team chat; #1748 Weapon camouflage: a baked file's name only of what is baked; #1750 Free for all: no ammo zone serves anyone; #1751 STALKER maps: Free for All only, Team Deathmatch not offered yet; #1756 Free for All on its own maps without ammo crates; no exe resupply rule; #1599 Patch 115: a dead selector's death animation stays in its set's lists; #1762 Make replay key frames only of worlds the match server took; #1761 Voice: take only what the games' encoder makes, hold a loud speaker, rest after 30 s; #1766 Self-test: weapon camouflage's section holds the build's bake_name entry. Without a server sha256 `c4b0d5c080b5728b0416f85000699b99535ff8ec5a70f84dce4e055b399a9e1c`, with `--server=skhid.link:1234` `d55e23e917c2b04fdce0e53198bde676192d6105166f9fd424b8e0d337631087`. The ZIP: 17303922 bytes, sha256 `8f88642a3967df1e7614c2510328c174c368c7377f00058c22cfc2213300ce4c`; the server data: sha256 `5378e0dd63123bae6d1268488f5928e79aff8a81c429e35207c1e6d89de87c41`. Its content: `resources.db.patch_57` (1166914672 bytes, sha256 `b5a512ffa2f12a6fa5c9c2935e2b0b2eed3c9ee7fed1d763a9ad1fbf9aa75cf5`) |
| Revision 58 | Released 2026-11-13 12:31 UTC (tag `026g-rev58`, `main` 8a0df40). Shipped: #1764 World check: a held artefact's slot is an artefact slot, its amount at most its item's uses; #1765 Patch 115: weapon animation indices stay in their tables; #1763 Chats: a player's name, tag or line never read as markup; #1773 Silver: 30,000 for finishing a match, and kills pay twice; #1774 Free for All: no player limit of its own, the room's (20 at the most); #1772 Training Camp: half the perimeter spawns to the centre, more on the islands; #1775 Training Camp minimap: the whole ground framed on the crater, fading out; #1776 Free for All: half the perimeter spawns of 16 maps to their centre. Without a server sha256 `fb6e631bc76fc8caf076856e0e88116cc6430a9cc007becaa419c33d0b7ba0ec`, with `--server=skhid.link:1234` `3b2e5c2ef492dd88824bdde9fa3126ff7b2c47c3f55d3326f5d1acb4d9ff8799`. The ZIP: 17306391 bytes, sha256 `8eecd102747b8e1705313f255fd910f59ff7ac1d9a7dc998d7b6135633384bbe`; the server data: sha256 `4dde6a7576c0519e99a6141c1801f2cea5ee10b4732a6c4c2b198f99f1d41efc`. Its content: `resources.db.patch_58` (109327361 bytes, sha256 `3267a026714ac3b8bc3e174bfb51d16a2d3bdb35fb393abbea8cd2207da0c8a1`) |
| Revision 59 | Released 2026-11-14 15:39 UTC (tag `026g-rev59`, `main` 605d2fb). Shipped: #1635 Voice: speech 6 dB louder with a soft limiter, the radio's static a quarter; #1780 Rooms list: the member panel never shows who is on which side; #1781 Weapon pickup: a late joiner cooks a departed donor's gun before the load; #1782 Voice: directional within 15 m, radio past it, near level as revision 58; #1783 Voice: in a free-for-all everyone hears everyone (stacked on #1782); #1785 One-off release script: 1000 rounds of every ammo type for every account; #1787 Military Warehouses: not played, its Free for All row out of the dictionary; #1788 Wiki maps: Free for All with its spawns, and the maps played in it alone; #1795 Freedom exoskeleton: lighter, two ammo bags, top mobility rows; #1794 Colt Python: a level-14 pistol, one hit to the head and two to the body; #1799 Colt Python: damage falls to 70 % at the most; #1804 12.7x54 PT: the bullet 50 m/s faster (370); #1796 Freedom exoskeleton: armour 88, 17 kg, more slots, and built-in bonuses for the rolls it lacks; #1806 Duty exoskeleton: 22 kg, two item slots and ammo bags, three gun rows built in; #1793 Ported maps: stock film grain; the STALKER maps' sun, matte grass and stock ambient occlusion strength; #1802 STALKER maps: loading pictures captured again, with grass; #1811 Larkspur's activation heals every body part; #1809 Military Warehouses: played again in Free for All (revert of #1787); #1812 Skills: Brothers in Arms a tier-1 single point of -50%; Battle stance +4% a rank; #1798 STALKER maps: bushes rustle under a walker's feet; #1790 Training Camp: Free for All inside the base's fence, a truck in each gateway, spawns on the raised floors; #1801 Voice: plain and from its side under 10 m with a gentle fall, the radio from 10 m; #1815 Voice: the plain voice 1.5 times louder, the radio's static at the live level; #1803 Options: test the microphone (10 s recorded, then played back); #1792 London Free for All: no spawn on the rotunda's third storey; #1817 docs: document GE-Proton11-7 WoW64 startup setting; #1818 Sniper pants: their pocket size +1 back; #1819 Free for All: half a second of spawn protection on every map; #1820 Training Camp: its own map theme (music@2); #1821 Exoskeletons: eight built-ins, the client's most; refuse more; #1823 Lobby: the stock Fix button is not in the movie at all; #1816 Inventory: Sell duplicates in the Fix button's place; #1824 Free for All: the cover rule, no spacing between spawns; Rudnya at the owner's 56 picks and 4 roofs; #1827 Free for all twists: Racket (sniper rifles and silenced guns become an AK-12); #1828 Free for all twists: Cowboy ("Showdown"), everyone a Colt Python, 10 %; #1829 Free for all twists: Cowboy is "Saloon" (Салун), not a duel; #1822 Options: choose the microphone; the greyed PTT checkbox gone; #1826 Free for All: every other map's spawns by the cover rule (stacked on #1824); #1830 Free for all twists: every life has its ammo, the twist's ammo never charged; #1834 Patch 146: the grass sort's comparator sums the distance in one order; #1836 Free for all twists: Racket's ammo the simplest way, its arms read once; #1837 FFA twists: named "FFA: Racket" and "FFA: Saloon", tickable in private rooms; #1839 Microphone list: a pick takes effect at once, Apply saves it; #1840 Racket: one AK-12 magazine per free ammo bag. Without a server sha256 `88b25e145bce5def6d0ca49f7edb0e3b7866f61eaef8d3bf0dd588eabd6b7c30`, with `--server=skhid.link:1234` `9c0eec7f872ebb137f9999ed1fdf6c8d6609338823100669de661b82c6ec7988`. The ZIP: 17320529 bytes, sha256 `612760c799c0028b7cc9e94105159924f73c9988d97f231459db0e3af479d758`; the server data: sha256 `25f78601aaa20f178bee0700f0e06ee77b75e35a9f2df7c4bc3182a650de11c5`. Its content: `resources.db.patch_59` (133868506 bytes, sha256 `c330b3e3a41b61d562b31faa51046232ac97f1761b178feccb30078bbc184283`) |
| Revision 60 | Released 2026-11-15 16:26 UTC (tag `026g-rev60`, `main` 4fd451b). Shipped: #1714 Patch 70: the baked textures' folder holds 3 GiB, the list grows, the oldest let go first; #1849 Artefact tree: row V at 17 points; #1865 Read a target shown with its clan tag as the player; #1848 Rooms: any public queue of three opens another room; #1876 Voice: take a seat's datagrams from its network, not only its exact IP; #1844 Keep every item's built-in bonuses in one order, ammo bags first; #1871 Free for All: Experimental Pool, School and Vostok (with its ports) spawns at the owner's picks; #1877 Freedom suit: hip-fire accuracy in place of stamina regeneration; #1908 Free for All: Mamayev Kurgan (native and v0.21) spawns at the owner's picks; #1851 Voice: the whole mix 6 dB louder before its limiter; #1887 Patch 144: the Settings' Game slider lowers the game's sounds, not the music or the voice chat; #1924 Free for all: choose from a map's whole team-2 group, up to 128 points; #1920 Free for all: never respawn at one of the last two points; #1967 Settings: hit marker list (All, Kill marker only, Hidden); #1964 Every run's logs in files of their own (patch 147, updater, crash reporter); #2021 Voice: opponents within 10 m hear the plain voice in every mode; #2022 Hit marker list: Kill marker only shows the whole kill marker; #1999 Patch 148: an empty shot is not logged; #2056 Voice: an opponent's speaker in the talking list is pale red; #2060 Voice list: a name never a key of an object; #2061 Rooms: "(owner)" only in a private room; #2055 Updater: PLAY stays off under 5 GB free on the Documents drive; #1854 Winchester and Colt level 10 and pricier; Saloon 20 % in two variations; Racket's AK-74N in level-10 rooms; no twists in private rooms; #2063 Rooms: each card picks a map, then its weather (every map alike); #2067 Drop Windows 7: client programs on i686-pc-windows-msvc; #2066 FFA: Saloon (Winchester) by name, Saloon 5 / Winchester 15; STALKER maps last in the create window; #2071 Rooms: each card draws its mode, map and weather from pools (no mode or map twice); #2075 Racket: clips of the gun's own ammo unless the kit already holds that ammo. Without a server sha256 `6d802a597f357ebcd85507502db7c984080d64134db5c75fca8a7d5fb3ccf1e6`, with `--server=skhid.link:1234` `c60b0e6db8bf8fd7497c759de656d74b65eadcef1e01ad6bdb758a2f44764a36`. The ZIP: 17370244 bytes, sha256 `580590d0d7438f7f128a36fb4e974da992a0330f6eb97d5e70dc13b49655b9e2`; the server data: sha256 `ea91f7ba4dffd1e7f504cbe8a13ba10c3cf8e835acb8a3d97ed6f157d8b963e8`. Its content: `resources.db.patch_60` (85997820 bytes, sha256 `dab6e8239f64c43e6d5296ab8198e607bdb65cc1de644a1ea610add53bd80142`) |
| Revision 61 | Released 2026-11-15 21:20 UTC (tag `026g-rev61`, `main` 71c95d6). Shipped: #2078 Winchester 1894: damage 0.94, two body hits through every armour; #2079 Training Camp: no map theme; #2083 Training Camp: its bonfires burn (the game's own fire zone); #2080 Shop: "Hide owned" remembered with the account; #2084 Training Camp minimap: the three trucks in their gateways; #2085 Training Camp Free for All at the owner's 47 picks; the map test's counts brought to the data; #2086 Vostok Free for All: a spawn on the checkpoint's roof, and roofs walkers stand on; #2095 Complete 0.69 scope coverage and fix attachment alignment. Without a server sha256 `522239d586204a20cf95b9a1824d550e7549b6c57ec7ad21f2e9583cf5be8259`, with `--server=skhid.link:1234` `bd412d1654ecaf0279ad54e58bf330684a61c1da62d9eaa035271ea56e1506cf`. The ZIP: 17370386 bytes, sha256 `4db254d1eff6fe6b43c928a12dc6595af7029ee947883ba72b9526f42d08a0b4`; the server data: sha256 `59099291738aa268d4974c78a4f9f7778a60cd4ca16a272909aa1544d0c5f77e`. Its content: `resources.db.patch_61` (829758135 bytes, sha256 `3c3131781ecefa8074c85eb56164e52d2ffeccd414b5fba30178e754431e1856`) |
| Revision 62 | Released 2026-11-16 14:53 UTC (tag `026g-rev62`, `main` 13a0a6a). Shipped: #2093 Patch 151: a gun-stock hit disarms a trap; #2107 Voice: two push-to-talk keys, the radio's (team) and the 10 m voice's (everyone near); #2108 Voice: steadier sound (quiet microphones raised, a limiter that turns the mix down, a deeper capture queue, Opus FEC); #2111 Voice: the listener's game brings every speaker to one loudness; #2113 Patch 152: F11 saves a screenshot, F12 one without the interface; #2112 Voice: "Microphone sensitivity" is gone (the listeners' games level every speaker); #1841 Torrent downloads: signed torrent in the ZIP, the site's links, the bootstrap, the updater's BitTorrent by libtorrent; #2115 Voice: a wall between two players makes the 10 m voice quieter and dull; #2117 Rank badges: end-game price ladder (Alpha 100M); #2118 Voice: the nearby voice falls to nothing at 12 m; #1846 Battery hit: strike with a carried battery (ram and shove); #1860 STALKER maps: Fire Station in Free for All (Dark Valley, Vehicle Station, Sports Center held); #2119 London Free for All spawns at the owner's picks; #2121 Patch 153: a step in water wades (pack water-steps); #2123 Fire Station Free for All spawns at the owner's picks; #2124 Snow-20: vest, pants and gloves match the Sniper set; #2125 Step sounds: dry leaves step as the default step, as 0.69d; #2128 Patch 153: a step finds what the capsule rests on (thin walkways, rails); #2131 Patch 153: a step on a miss sounds on what the capsule touched, as 0.69d; #2132 Release: the torrents' signing public keys (live and test); #2133 Chemical Plant Free for All spawns at the owner's picks; #2135 Dev shell: the Microsoft libraries' hash as Microsoft serves them now. Without a server sha256 `19d48d6c41c8fd2977ba7ae45c4fe0aa57df95f63c12a9b9fc604fd693c4460f`, with `--server=skhid.link:1234` `0b8547aa396a0382f44638cb8d1dcf7774101553a6a2d32bba3f442550d70322`. The ZIP: 18712647 bytes, sha256 `37cb0f46f16d183cc7329302098927cb97c27ab4a0e3f2659ddb1d07a13b18a2`; the server data: sha256 `b54b4b31faf42710206987f6744f768fe90d730ce0c3eefa063533859cb7745f`. Its content: `resources.db.patch_62` (525923923 bytes, sha256 `7cb24c87787e09bbe17277351986a2fad21c066f5b6601e6f393ae6f49bd08ff`) |
| Revision 63 | Released 2026-11-17 00:33 UTC (tag `026g-rev63`, `main` 2f795d7). Shipped: #2139 Tab list, names only: long names no longer cut; #2138 Mamayev Kurgan: the tunnel top open to players; #2130 Patch 156: console command `collision` draws the level's collision geometry. Without a server sha256 `39632cff921369621aec17db47ed159f510934ee5c48fe23375b79e511b38349`, with `--server=skhid.link:1234` `b2eb8184f2661a3d12c63ff90a31acb971858cc0dcc6a834572070032186df59`. The ZIP: 18721194 bytes, sha256 `7c27dff6a92be71739ee31955c216a8f49433106e0cd7866311470f4226613da`; the server data: sha256 `ad761288346dd8de92f6e91c9fc9c621f8b1b7c6dc8bc7df197dbbee18b1a58d`. Its content: `resources.db.patch_63` (21636289 bytes, sha256 `2acb00ff9c16325cd6779bf1dff17edba31210c122fd3f80698cd26d97c3a33f`) |
| Revision 64 | Released 2026-11-17 16:28 UTC (tag `026g-rev64`, `main` 830ebc0). Shipped: #2142 AKMSU optics stay on the gun: weapons-069@19, scope-fits@13; #2143 Patch 157: Ctrl+V pastes into the console's line; #2145 Patch 156: collision fill (translucent surfaces) and room for 131072 lines; #2144 Patch 125: the game sends its code blocks that are no module; #2150 Updater: with torrent on, don't wait on an unreachable site; HTTPS whenever it answers; #2151 Vostok v0.21: no sky seam where the mountains meet the terrain; #2146 Patch 107: the console types the keyboard layout's text, as the chat; #2148 Patch 158: the first-person eye stays out of the level's surfaces; #2152 Wiki: Simulators section (recoil and spread by aim, stance, skills, gloves, arms); #2149 Patch 159: the console's output scrolls; #2153 Patch 85: a bullet record whose shooter has no gun in its slot is not made; #2141 Run logs in game\logs; the old ones deleted; #2154 Add Croatian game localization; #2157 Port three 0.21 maps and preserve original lighting across five day maps; #2158 Use the patch server by default for releases. Without a server sha256 `33fb97bf7918b0535608e3962c313b866869739c7bb8619b48cbf518027d19db`, with `--server=skhid.link:1234` `72d684116c50694d4ae92030eb5f2e1114ffce75d5a0a8ba99ebe2c91bbde536`. The ZIP: 18757536 bytes, sha256 `678b1b1310f25b83cb29c22cbdd76b22242dc76fb48933f9295fe45d6f2d9381`; the server data: sha256 `ff93e435c8a596cddad002c9d19ea7b0a91a9c8466ddb19d98ab574de3add6c1`. Its content: `resources.db.patch_64` (382682275 bytes, sha256 `3d6f1c033ff6590ee1e40f533abe4a18c17498002985207ac880b167cb5f967c`) |
| Revision 66 | Released 2026-11-18 19:54 UTC (tag `026g-rev66`, `main` 74d824e). Shipped: #2159 Record revision 64 test patch baseline; #2162 Publish torrent downloader with tracker and peer diagnostics; #2163 Add automatic regional relay fallback with native UDP forwarding; #2164 Relay: a probe, a reset sign-in or an idle client no longer takes the service down; #2165 Patch 150: the game shares by BitTorrent in matches too; #2166 Black Market Medkit: heals in 1 s (2 s to activate as before); #2167 Patch 58: kit keys pick nothing for 1 s after the kits appear; #2168 Chemical Plant v0.11: a picture of its own; #2170 The five 0.21 maps in day, rain and evening, drawn the 0.21 way; #2171 Patch 158: the eye's ray goes through leaves; #2169 Relay: the site under the relay's own name (by.skhid.link); #1543 Patch 122: room for 32 particle effects in each presenter, no entry past a full list (crash at 0x2ACC7F); #2172 Patch 158, reviewed: the leaves' ray keeps its own filter; a surface under a leaf is met; #2174 simulation_changes.tsv: one next row for the two pending changes. Without a server sha256 `b215db73630a43c10d05d7f63924271aaba5506f8c60e5b60d29ad472331568a`, with `--server=skhid.link:1234` `e72aa04637af83583fca933e5298ae83f1ff39739a7d787549c7eb8413e90050`. The ZIP: 18821507 bytes, sha256 `4fab872de6a3a42c315372acb490ce569737d42482bb8278f77db151ba84fb71`; the server data: sha256 `3fa040530e172cc7e6c305ef2fd5f5fa9e91798582b75197ef6834b28d30a3b5`. No content patch of its own |
| Revision 67 | Released 2026-11-19 14:50 UTC (tag `026g-rev67`, `main` 8be5fc6). Shipped: #2178 Chemical Plant v0.21: day, rain and evening; #2213 London in rain and evening: maps 276-281 (pack london-weathers@3); #2224 London's probes as 0.31a2: reflection-only windows, specular 1.2, box projection per probe, authored shapes; #2235 London's cupboards wood-brown, as in 0.31a2 (pack london-textures@1); #2236 London drawn with its own build's tone curve (three-maps-021-lighting@9); #2210 Relay: peers are identified by address and route; #2253 Content: Flag of Kosovo and Coat of arms of Kosovo decals. Without a server sha256 `fa2bdb644666257bd141e28a3471d0f5030aa1b01fed3623526c9e5e4b05538f`, with `--server=skhid.link:1234` `6eaa67b9a8e696c040ed8195fd64398c6da496324cd7cdfb1a76177bf24f819d`. The ZIP: 18828040 bytes, sha256 `377abfab317f4541da1956295be5a83999bcc9eb489c9971988c97c58faa579b`; the server data: sha256 `035434b07dcfba1e101493045a9aafeeff2d99b8de732b5464784ac21ad1d940`. Its content: `resources.db.patch_67` (446599056 bytes, sha256 `63127a5532bfde428c120e81e280cc723db5e66415b4000a00cb6a171f64d93d`) |
| Revision 68 | Released 2026-11-20 16:57 UTC (tag `026g-rev68`, `main` 513196b). Shipped: #2258 Medical tree: the antitoxin's skills (Sharp Eye, Second Wind, Concentration); #2259 Rooms: maps by build (0.26, 0.11, 0.21, 0.69, STALKER); #2264 London evening's vine bushes: their dried-leaves material set, as 0.31a2; #2269 London rain's sand over stones blended as 0.31a2 (sand_base_alpha_vc); #2263 Rooms: the create window starts with the last room's PIN typed; #2272 Rooms: a private room is made by one request; #2262 Rooms: a leave that ends the match still takes its member out of the room; #2090 Lamps: a lit alarm lamp's red ambient light goes out with it; #2092 Lamps: lit kerosene lamps break, their flame goes out; #2094 London's campfires burn; #2097 London's and Vector's lighting: three environment probe fixes; #2270 re-kit: decal priority sort; 0.31a2's decal stage matches; #2275 Lamps: kerosene lamps break on every map (Fort and Chemical Plant v0.21); #1588 Notes: DXVK's performance settings and why each stays at its default; #549 Docs: distinguish London spawn-protection times by mode; #1581 Add the Rust client transition plan and work log; #1583 Notes: fullscreen refresh rate and DXVK's fullscreen exits; #1112 Notes: the scopes work's handoff (paused 2026-11-02); #1274 docs: 0.69 pixel-correct shooting and backport assessment; #1578 Notes: the OLTA resolve runs; why the Radar glass bricks show rows; #468 docs: retail 0.69d0 netcode, prediction and hit feedback; #472 docs: porting 0.69's netcode to 0.26g and srp (feasibility, phases, tick length); #467 Notes: retail Research markers and the stock artefact glow (folds #378, #379); #1835 Patch 146 notes: the partial sort and push_heap copies; one re-kit name for 0x1603B0; #2072 re-kit: grass_cook::on_layers_loaded and its stack per grass instance; #355 re-kit: pain regenerates through damage_model::tick (item regeneration bonus applies); #2298 Match history in srp.db, its API and the Stats tab (/stats); #2290 Updater and launcher: the relay route (auto / on / off), and why the server is not reached; #2299 Stats: the day's leaders and the all-time totals; #1544 Face choice: each account's face, chosen in the lobby, drawn by every game; #2300 Stats: a match's map with the rooms' own picture of it; #2301 Sign-in screen: no VPN advice when the server can't be reached; #2303 Face choice: a stray file removed, a lost choice asked again; #2302 Stats: all time as the other tables, fewer lines; the header's short tagline; #2304 Stats: a match's replay from its page; #2305 Stats: a map's picture leads to the map, as its name does; #2306 Relay: the site's name on the relay is playskhid.link. Without a server sha256 `4daf74b2cbefcea142265540f52e74d94cdb003e0fe657e628580d3e5a7bd4f3`, with `--server=skhid.link:1234` `4eaffe4f6c825bed085c6f43b3b9ebd9bbb9debe920882b18b0810951229a68b`. The ZIP: 18863136 bytes, sha256 `8d2906e0b6d859254dcb46b9c138e8dd75bba46664e11bff410cb6316f4071d4`; the server data: sha256 `f8f4c16f743946fb011af266e520b7db3bb78e312b4f1f66676b0bc541fc88af`. Its content: `resources.db.patch_68` (281699713 bytes, sha256 `88b6efcd2e1b6800a39def404db559d4f456eb6a05a6df334d839c9279e0ca47`) |
| Revision 69 | Released 2026-11-22 09:46 UTC (tag `026g-rev69`, `main` c81f78e). Shipped: #2318 Antitoxin: a hit no longer stops it, and it lasts 15 s; #2320 Stats: boards sort by their headings, no Level, item icons in the favourites; #2316 Decals on the STK2 jackets, trousers and exoskeleton bodies; #2308 Site: the game's eleven languages; its names in each, a picker in the header; #2309 Site: its own words in per-language files (English in the code, the rest in words/); #2312 Per-weapon counts: client patch 165, the world's block, the match result; #2313 Per-weapon stats: the history's tables, the API and a player's Weapons list; #2323 Stats: leaders to 20 or 50, players past fifty, averages from 5 matches, match teams sort, the account's id; #2324 Stats: name history (kept names, on the player's page, found by search); #2325 Patch 166: a part of a tick moves a body at rest; #2327 A bake used and not saved is not listed; #2329 Patch 167: no white hit marker for a hit through a wall; #2330 Artefact tree: Courier (534), the dead kit's artefacts come along to the next kit; #2331 Tests: no data-repeat tests; #2340 Patch 169: the forward effects draw as 0.44a5's; #2334 build-content: the battery rule's unchecked reads (walker twins, each place's collision_geometries) are present in every map project; #2350 Rudnya (v0.69) @4: the map through 0.69d's own data, and 0.69d's metering (three-maps-021-lighting@10); #2332 A part of a tick walks, and says a player's speed, as a whole tick does (patch 168); #2294 Shots in sights and scopes as 0.45a6 shows them: the aim aligned to the idle pose (patch 172), 0.45a6's fire clips (shot-kick-045@1); #2347 World corpus: retired/, for recordings main's content no longer matches; #2351 Faster builds: the exe in 5 s, the dev shell in 0.2 s, quicker movies; tools/dev and tools/test-build; #2352 Patch 173: armour penetration does not fall with distance; #2355 build-content: steps cached by the bytes they read; --delta-from micro-patches for local tests; #2354 Console and logs without the lines that tell nothing (patch 174); #2358 Patch 175: every wall costs a bullet something, k = 1 - (A / P)^2; #2356 Captures straight into a map: srp-map-sur, patch 176 (SKHID_CAPTURE), capture.py; #2359 Patch 167: white hit marker through glass, foliage and cloth (armour 0 is not a wall); #2307 Weapon attachments: scopes, muzzle devices and grips as one system after 0.69d's modules; #2360 Wiki: drop the calculator hash test; #2361 Patch 177: a hit that takes health breaks the breath hold; #2357 Station in Free for All, spawns by the spawn rule; #2293 London is "London (v0.32)"; the lists show the 0.32 and 0.42 Londons after the 0.21 maps; #2346 London (v0.42): 0.44a5's reworked London as a map of its own (maps 290-298), with patch 169's forward effects; #2349 London (v0.32): the live London's maps play 0.32a4's own projects, with the owner's spawns, picks and breakable lamps; #2363 Freeze Tag (mode 12) and Artifact Hunt (mode 13); #2364 FFA: Saloon (Winchester) back to 5 %; #2365 Rooms: an open room whose match has no place left is full; its newcomers queue; #2362 Lobby: attachment filters with their own icons, Appearance in the weapon menu, attachment stats as bonus lines and in Alt; #2367 Freeze Tag and Artifact Hunt on every team map; #2366 Patch 178: the ported Londons' grass lit through by the sun, as in 0.44a5 and 0.32a4; #2370 build-content --delta-from: the server game data on a large delta too; #2369 Training Camp: Team Deathmatch and Freeze Tag, every team from the Free for All points; #2371 Artifact Hunt's London configs name their build (srp_build): main's server refused its game data; #2372 Research: School's second layout (maps 500-502); #2373 Patch 179: a shot ends the shooter's protection; #2374 Rooms: a pool of 512 entries (333 maps cut at 256 dropped both Londons and every map after the 0.21 ones); #2376 Artifact Hunt: the hunt forgotten when its match's scene is left; #2375 Research, School's layout B: cover at the three units; #2378 Patch 182: a streamed texture with no free slot of its size takes a smaller one; #2380 The technical tree: the fourth skills tab (exe patch 180); #2382 build-content: a lobby code edit rebuilds in seconds with --delta-from; #2379 Distance detail: sun shadows follow High and Maximum; #2383 Forest Protection: its smoke in the carrier's own first-person view too; #2385 London (v0.42) version 2: the donor's own switch sets, the rain's empty texture left out; #2384 Research, School's layout B: the two halls' cover; #2386 Freeze Tag: frozen players' names ice blue in the Tab list; #2390 Military Warehouses: Free for All with a twist only; #2389 Patch 54: a press that fires an artefact restarts its kind's cooling copies' cooldown; #2381 FFA: Roulette, everyone the same random hand of three kits from one level band; #2387 Fire Station: the west roof ramp drawn as planks (stalker-maps-2@5); #2396 Patch 182: texture_pool's log line no longer overflows its pieces; #2395 Release: new patches also go to Dropbox, its address before the patches server's; #2399 Medical tree: own icons for the drug skills and Additional Medicine; #2398 Brazilian Portuguese: the game's twelfth language, and the site's; #2401 Roulette: one gun a kit, and a pistol hand now and then; #2403 Rooms: every vote card draws from the whole pool, one free-for-all at most; #2402 Site: drop the equipment page's intro texts and "small" from the home page; #2404 Site: Skhid-get.bat under the download button, no .torrent and magnet links; #2391 Launcher patch 17: a download says which file of how many, "(5/69)"; #2407 Freeze Tag: a team frozen whole with nobody on the other side draws; #2409 Release lists: every patch and the game's archive get their Dropbox address; #2388 London (v0.42) version 4: the donor's programs of every pass; sets without programs take the nearest players' set; #2394 tools/test-patch: a test patch of only the changed files, in a minute; #2392 The Room: camp @21, lit by rule from 0.69d's own data (lighting @11); #2397 Patch 183: the g-buffer's parallax constants as 0.44a5 sets them; #2393 London (v0.32) version 2: the donor's own switch sets, missing textures and windless meshes by rule; #2405 London (v0.42)@5, London (v0.32)@3: London's profile on the rain too; #2400 Lamps: a broken tube lamp's room probe keeps only its share without the lamp; #2411 mode-maps/make.py: stable Freeze Tag and Artifact Hunt ids (ids.tsv); #2410 Tactical reload for the Vikhr, SR-2M, UMP-45, AEK-919K, PPSh, Vepr and SVU-A (pack tactical-clips-rebased-069@1); #2412 Lamps: a dimmed room probe is never darker than the rooms beside it; #2414 London (v0.42): the battery mode on London's own spread of batteries; #2416 Lamps: a weather's probe takes the day's lamp light out wherever light is left; #2417 Drop the ammo top-up script: it was never run and will not be; #2419 Skhid-get.bat: the bootstrap of the rev68 updater, built; #2418 Patch 190: the hi-Z occlusion no longer drops probes and ambient lights, nor lights for a frame; #2421 Wiki: Modes page (every mode and the FFA versions on one page); #2423 Wiki modes: no map lists; the match page's mode links to it; #2408 Freeze Tag: thaw in 4 s, auto-thaw after 2 min, last one fighting on the map; #2424 Wiki modes: Freeze Tag's auto-thaw and last fighter (#2408); #2425 Release 69 content: London (v0.42)@6, the Room as live, compare's server flag; #2426 Stats: a player's skills, and player links by account id; #2427 Release 69: the exe patches' self-test passes on main; #2428 release.sh: the new patch's row is the one upload-patch published. Without a server sha256 `e049e5a05056962413d0bc7c1aa797ce389dec43b535b129c1d4e287a65b2066`, with `--server=skhid.link:1234` `769cb4634e074c518dac644a4c0d3a48c0ad791d1b5d68a0fc8f613405432b33`. The ZIP: 19451866 bytes, sha256 `c351421fcfa3cc77c3185d0814b65acf8f0bf4746f5a51e06590e1281b595fc0`; the server data: sha256 `cad4c786a008542b7e849553b6066e187cf37fff220e64c9421bdeb8982ec301`. Its content: `resources.db.patch_69` (3698326100 bytes, sha256 `8859e1381de5df139217d32dc0a6609112c042483fe28417615a14a89585b815`) |
| Revision 70 | Released 2026-11-22 10:52 UTC (tag `026g-rev70`, `main` 3288f3f). Shipped: #2430 Freeze Tag: the HUD gets all six values; 1 v 1 players off each other's map. Without a server sha256 `c88688a4026dadf778c1fcf5caf8bf9a4be7f47b52417652ecbf5eb4428bb790`, with `--server=skhid.link:1234` `d175de10907fc985edcb137a18cdfdb2feafcbfe303d3d2620e53ef15d5445f3`. The ZIP: 19452115 bytes, sha256 `0748037095efb58c228eace5819d378f558b3d661476139e6f86e65fa8fe3a54`; the server data: sha256 `cad4c786a008542b7e849553b6066e187cf37fff220e64c9421bdeb8982ec301`. No content patch of its own |
| Revision 71 | Released 2026-11-22 13:29 UTC (tag `026g-rev71`, `main` 31308b4). Shipped: #2431 FFA Roulette: its name does not show its level band; #2432 Release: --end-bot-and-private-matches waits for the normal matches only; #2434 Freeze Tag: the last one standing is shown only with two teammates frozen; #2435 Freeze Tag and Artifact Hunt: an entering place always spawns at its entry (the rejoin crash); #2436 H&K G3SG/1: a 10-round magazine, more recoil, less stopping force; #2437 Freeze Tag: frozen teammates ice blue on the maps and over heads. Without a server sha256 `d1e5e5987f559596f06750b00c7c3efea4817089edaf39e3c71f6e1af8d21487`, with `--server=skhid.link:1234` `a1fabf31484ba02d5edb152bd417fc5a444d2a923e85950e3ddcafbd4ce2bad8`. The ZIP: 19452829 bytes, sha256 `92f81d08d34d3926b0a365d2aaec411f1e283a718bff7a86eb0497bd78a90f39`; the server data: sha256 `76ed51c1dd43549ead07d4e3f947301843b3db5a923f542fc144f5887b6e80de`. Its content: `resources.db.patch_71` (13519900 bytes, sha256 `f2f2af986d6d8bd738cca4c46aa17fd4a46f7d5d20f18dfb3eeaff41caf2e060`) |
| Revision 72 | Released 2026-11-23 04:20 UTC (tag `026g-rev72`, `main` 31a3b88). Shipped: #2438 Courier: the dead kit's artefacts found in its slots (they never moved); #2439 Freeze Tag: only the frozen stop in the pause between rounds; #2443 Modes page: fewer lines (rooms, Roulette); #2440 Artifact Container: a kit's slot made a pocket again by a click; #2468 Patch 101: a foot step in a state with no foot material is dropped (crash in step_manager::on_step); #2469 Patch 193: material_pair takes an id past its 128 materials as the default (no read past its tables); #2474 Stats: a weapon's kills per minute; #2472 Updater: a patch download that broke off goes on from its bytes; #2473 Updater: a slow address is left for the fastest one, from the bytes on disk; #2478 Artifact Hunt: the next respawn wave beside the match time; #2479 The score bars start from the match's own score (Freeze Tag, and every mode at a match's start); #2422 The ported maps' ambient occlusion at native strength (ported-maps-ao-1, london-v042@7, london-v032@4); #2490 Patch 195: a use's progress bar ends with the use (stuck "Progress" bar after a death); #2451 Patch 192: a damage zone and its players out of step no longer move memory; #2455 Freeze Tag: the pause's countdown with the kits, and no view drift after a thaw; #2477 Technical skills: Last Gasp becomes Oxygen Rush, after 20 s of tank use and at its run-out (simulation and world-format change); #2493 Technical skills: a Bear Trap trap takes 1.5 pocket units, three in five (simulation change); #2495 Crash reporter: an Open folder button that shows the saved report; #2494 Stats: the leaders' names are not cut; #2475 Grenade markers: teammates' smoke and toxic smoke get their own marks (patch 194); #2480 Technical skills: Tank Container (445), an artifact container with an oxygen tank (simulation change); #2496 London (v0.32): the red team's spawns at the owner's picks, facing the way out; #2476 Deep Pockets and Supply Pocket: a kit's pocket made the second weapon slot again by a click; #2491 Training Camp: the team project as day_tdm, a name the client loads (map 212 crash); #2442 Patch 191: a kill made in a re-simulation keeps its kill marker; #2444 Patch 100: flush a stopped voice only after the running processing pass (Wine sound loss); #1576 Patch 132: the camera before the start stays out of the walls; #2500 Technical skills: a Toxic Smoke grenade takes 1.5 pocket units (simulation change); #2505 Freeze Tag: the frozen glow covers the whole body; #2507 Freeze Tag's rounds end and start as Artifact Hunt's, by its code; #2509 Rooms: the big-pool draft test sized from the pool's pieces (fails on main); #2508 Ragdoll death camera: stay in the head, out of walls; #2512 Client patches: generated files are made by the build, not committed; #2513 Ragdoll: the fingers let go of the grip; #2514 tools/test-build: a part whose build failed is FAILED, and copies nothing; #2518 Freeze Tag: a player's saved tag by its state, not team + 2 (srp-validate's clippy); #2454 Site words: Russian and Belarusian; #2520 Generated files: the exe's inputs in one place, builds without an arena need no toolchain; #2452 Site words: Polish, Czech, Croatian, Serbian; #2453 Site words: German, Finnish, Hungarian; #2521 Crash reporter: keeps the newest ten crashes' files; #2377 Artifact Hunt: the same box on every base (artefact-hunt-maps@2); #2522 Site words: every language must have every text (the test names what is missing); #2523 Freeze Tag: the rule's saved bytes at their documented places (the writer shifted every field since #2507); #2519 Patch 196: a shot into a corpse plays 0.21's death sound there and puts its player in the dark; #2527 Web server: the history tests expect a match's mode_url; #2528 World round trip: the four codec sites of patches 115 and 122 named with their checks; #2529 Patches crate: Clippy clean again, and its own check row; #1554 AGENTS.md: a clear safe/unsafe boundary, and work holistically; #2533 Rudnya (v0.69) @5: smoothness maps drawn as maps, the blends' own numbers, 0.69d's cut of a blend by its second layer; #2096 Free for All: with few players, respawn near someone (30 m away first); #2536 Patch 83: the taskbar goes under a fullscreen game after Alt+Tab (Windows); #2531 vostok-layout: compare with the released map as it is since revision 57; #2539 Updater tests: play_skhid.bat without a language, and the patch suite in updater-replays; #2532 build-content's callers: the step API of #2355 and #2382; #2526 Squads: a squad made in a room brings its new mate in; #2524 re-kit: the animation player's tree and mt_draw's tick of a not alive player; #2541 The FFA point checkers join the srp workspace: no lock of their own to go stale; #2516 Ragdoll: a shot into a corpse's head takes its helmet off; #2542 Wiki simulators: a shot's three motions (recoil, camera wobble, gun kick), the view from the side and a custom gun; #2545 stats-page: the stats page's browser check in tools/check; #2546 v021d-weather: the day-source export by rule, the donor from its db, lamps with cube maps, the listed lighting pack; #2547 Wiki weapons and simulators in every language (built pages filled at request time). Without a server sha256 `dd7ba001d3208ff8cd5adb0d29dffd9c47c1a0bd37d4a1acfd66855e5656a7f9`, with `--server=skhid.link:1234` `b671618c79b9ca20a4d941945e694206c2dbce55291c484d3e66e091c5f6c96c`, the arena (`.srpx`) `ffa8ca5b3df39cd1691763c6a3f6b8d88ccdf98f6eaf4ff8b04b5de0884ac174`. The ZIP: 19486310 bytes, sha256 `73b9d65ad1631470532a33ddbc122806271b5c1f26081d4a0f9286de7a7a9d29`; the server data: sha256 `533d88f3eb9df3f4cc7d63f4dd528f19f8895ff1268ae76fb9f7d5b263a3268e`. Its content: `resources.db.patch_72` (221616996 bytes, sha256 `d1d5f6f8e41d95de498804e7136839a0abc1a82545a1e0cd9ffbc1467bca79ea`) |
| Revision 73 | Released 2026-11-23 17:56 UTC (tag `026g-rev73`, `main` baa9e59). Shipped: #2549 Wiki skills in every language (a built page filled at request time); #2550 Maps tab in every language; #2551 Damage calculator in every language; #2548 Wiki simulators: a burst's bullets take the camera's wobble of the step before; #2568 death-sound-021d@2: the corpse-shot sound is the scream alone, no body drop; #2569 Patch 199: the lobby is given the kit it shows whole, in one call (rev72 pocket-item regression); #2573 Item cards: every built-in line in one order, the tank skills' too; #2575 Wiki maps: Artifact Hunt and Freeze Tag; #2572 Artifact Hunt on the ported maps: the stock level's own points, not the batteries' (artefact-hunt-maps@3); #2574 Patch 132: the camera before the start never inside the character (0.75 m, as 0.69d); #2577 Oxygen Rush: the tank's countdown in Spring's blue while the boost runs; #2266 Route check: 64 KiB each way per protocol; #2580 Courier: carry artefacts from a kit left alive (round modes' kit switches); #2576 VSSK Vychlop and SV-1367 Dusk: damage 1.75 -> 1.1; 12.7x54 PT faster; #2581 Weight at level 15: Packrat −3 % a rank, Athlete +1 kg a rank, carry-limit rolls halved; #2322 Automatic route: the relay only when direct really fails; #2582 Artifact Hunt: a death respawns in the wave the timer shows; #2583 Artifact Hunt: no respawn modifier in the waves; #2584 Updater: the launcher's PLAY closes games this folder left running; #2074 Patch 149: a key per item type uses it (artefacts, medicines, grenades, trap, oxygen tank); #2586 Weight values keep their types: carry-limit rolls +1/+1/+2/+2/+3 kg; #2587 Patch 202: a line in the patches' log when the game cannot take the mouse; #2590 Options > Controls: related keys together; #2554 Rudnya (v0.69) @6: each fill light's own 0.69d facing, three-maps-021-lighting@13; #2579 Rudnya (v0.69) @7: fill-light boxes and cylinders as 0.69d draws them, blends by their own technique; three-maps-021-lighting@14; #2592 Settings > Controls > Bindings: the keyboard, the mouse and every binding in the Settings' skin; #2596 Controls tab: the lobby's keys on the right for reading; the Bindings window match-only; #2595 Wiki: artefacts page; #2589 Artifact Hunt: the carrier shown on the minimaps alone; #2598 Content: Snufkin and Snufkin sitting decals (not sold). Without a server sha256 `2479c517b4981c642227b316e456ad689ac059070d6ed2749811d156135bb499`, with `--server=skhid.link:1234` `55270225d88ccefb29b86ae857f2a0fa78041f34221b1dd37dd7f9161b6fcf35`, the arena (`.srpx`) `5cb0105d392f925c3c422d9b5b7f64a78b08bca84921b1c2d0812b9172d7de03`. The ZIP: 19511077 bytes, sha256 `bb143e459637a1c311b7a72824f3d63af4a3a6d0f0a25d6efb1d6357501800f6`; the server data: sha256 `26bc718a95d0837da5bac19ef3cdb3004d2e59159fec249a3066effab60c731a`. Its content: `resources.db.patch_73` (189731711 bytes, sha256 `bd8469250dc6ed43ed6d756f395c1c645a49c545bc285e00682d729f1b0c80c0`) |
| Revision 74 | Released 2026-11-26 20:38 UTC (tag `026g-rev74`, `main` 65bfb02). Shipped: #2607 Calculator: VSSK's built-in bonus beside the ones it rolls; #2613 srp-069d: Skhid (Схід) server for Survarium 0.69d; #2614 tools/check: srp-069d rows (cargo test, check-public) and its AGENTS.md section; #2628 Add Bottled fumo and Neco-Arc as give-only decals; #2637 Add 299 camouflage patterns and rebalance match rewards; #2627 Freeze Tag: clear halos on exit and freeze mid-round joiners; #2643 Camouflage atlas: drop-only items, translated names, real drop-rate edits; #2638 Fix weapon decals appearing on faces that share texture coordinates; #2648 Stats: Kills/min and Experience/min in the In matches panel; #2649 Artifact Hunt: no marker over an enemy carrier's head, the minimaps alone; #2651 Updater and server: drop the one-time restore of resources.db; #2653 Patch 205: a reload left after the magazine is in keeps the new magazine (reload-commit-1); #2658 Patch 210: the sync log (SKHID_SYNC_LOG), the owner's desync and map diagnostic; #2645 Wiki maps: anomalies, and how each gives its artefacts; #2650 Restore 0.69d0's sight size for every gun: eye plane and first-person projection; #2666 Match server: the desync capture, both sides' worlds at a split with their first differing field; #2662 Second sights: an optic on the gun's side (0.69d0's MPR45), switched with Y, simulated as retail; #2670 Remove an approved batch of dead code (0.21d stack in srp-026g, mode intro, small items); #2668 Docs that no longer match the code: AGENTS.md, skills, READMEs, notes; #2659 srp-069d: docs and comments that no longer match the code; #2667 Comments that no longer match the code (srp-026g, client); #2671 Freeze Tag: the last fighter's red mark on the maps after 15 s with a countdown for everyone, and a mode notice; #2652 Camouflage atlas: the owner's selection, 301 items (camo-atlas@5); #2672 Cleanup answers: retire the standalone downloader and balance-refit, fix stale references; #2673 Freeze Tag: the last fighter's reveal as a short popup, no countdown; #2676 Camouflage atlas: MM-25 stitched at its own scale; #2675 Site: Skhid-get.bat link says it is for blocked downloads; #2680 Patch 211: the world of a tick, so the desync capture gets the split's own tick; #2678 Prompts name the bound key, in the player's language (patch 212); #2681 AGENTS.md: the full tools/check only for a release; #2683 Rooms: four vote cards; every version of a map one map on the cards; #2685 equipment-069@6: the Snow-20 vest and pants take a camouflage; #2686 Rudnya's sitting skeleton's cap flies off when shot; #2687 exo-camo@1: the Duty and Freedom exoskeleton bodies take a camouflage; #2689 Apply progressive wear to combat artifacts; #2691 stk2-camo@1: the STK2 jackets and trousers take a camouflage; #2693 armour-camo-069d@1: 0.69d's camouflage maps for the seven pieces without them; #2690 Stats: Maps and Modes boards (side win rates by map and mode, mode popularity); #2697 School's vodka bottles shatter into shards; #2694 Red dot flicker: no hi-Z occlusion for first-person surfaces (patch 213); unfaded collimator reticle (weapon-modules@8); #2593 Rudnya (v0.69) @8: the sun's colour as the game reads it; #2682 three-maps-021-lighting@15: Rudnya (v0.69)'s shade as 0.69d shows it (0.26g's tone curve is 1 - 2^(-x)); #2699 Oxygen Rush: the boosted countdown in the hud's own blue, not Spring's flat blue; #2700 Mode notices: only in each account's first three matches of the mode; #2704 Number decals: Number 1 to 1000, given by account id; #2701 wiki: index as picture tiles, sections in play order; #2703 Wiki simulators: the weapon's Dispersion roll, on its base spread; #2710 Artefact wear: the power switch shows once the copy is on cooldown; #2707 Second sights: the scope's overlay by the switch's effective aim (the gun no longer vanishes on the way back); #2709 Freeze Tag notice: shorter, 20 s on screen; #2558 Scopes: the idle optics' glass, dark coated glass you see through (pack weapon-modules@9); #2711 Snufkin, Bottled fumo and Neco-Arc decals: sold for 10,000,000 silver each. Without a server sha256 `db3bc5bdbdf49af0fb2d1d478f43431914d67aaa4b94a0bcbcb604ff77f31acd`, with `--server=skhid.link:1234` `0e533fb97c43a8e9b7017a0a123f2eadb872d23abf61820b72d2b8bb35810a05`, the arena (`.srpx`) `4eed7797ff5e738c18dd46d661cbde73da31e5a87eb6c42b300e6995da33ce08`. The ZIP: 19544900 bytes, sha256 `d18209dade2816217ba51d549b123293a85431be218e2f7bff060d1301e780ae`; the server data: sha256 `a95ef0da488ee2b3ca54e15b9f67e83501445165815134572ad6ced9349e2bd2`. Its content: `resources.db.patch_74` (704666545 bytes, sha256 `794fb702ec47b6b3a4203fa892579397e53fc84cae2c603ce989fad14523f539`) |
| Revision 75 | Released 2026-11-27 23:34 UTC (tag `026g-rev75`, `main` 7889fa4). Shipped: #2715 Release: a stopped run keeps the patch it uploaded; self-test's Onyx hint check without 75 %; #2718 Patch 215: first-person optics and parts move with the view in TAA (no see-through optic); #2723 Larkspur II: a worn Larkspur's energy is its share of the whole bar; #2728 Patch 47: the decal editor starts only on a decal its item holds, and its preview reads only an entry there is; #2724 Artifact Hunt: a carrier who leaves drops the artefact where he stood (no free delivery on rejoin); #2729 Patch 205: an empty reload stays empty after the seat (the two-clip reloads keep their first pick); #2730 Patch 216: a Scaleform filter whose temporary target was not made is drawn without it; a death's breadcrumb once a life; #2597 Patch 203: the church's light line and seams, 0.69d's local probe tier (rudnya-069d@9, three-maps-021-lighting@16); #2698 Rudnya (v0.69) @10: the ground types meet as in 0.69d, no straight seams (terrain overlays cut by their masked weight); #2731 stk2-camo@2: the Novice's back print and collar, the loner's whole shirt and scarf; #2732 Patch 217: the exoskeletons' legs take the body's camouflage (exo-camo@2); #2267 Relay: log what it carried; sign-in lines name the route; #2734 Kit names per loadout: a kit renamed in one keeps its name in the others; #2735 Skills window: a right click takes a point back, confirmed or not; #2737 Add match input summaries to client reports; #2739 Match history: the matches of before it, made again from their recordings, ordered by their end; #2740 Strong Bones: its text says it does not raise the pain threshold; #2741 Damage calculator: the client/build stamp removed; #2742 Wiki artefacts: the power each activation leaves, and each kind's numbers by activation; #2745 Match server: log resource integrity checks; #2750 Patch 117: a particle presenter does not read back an entry of no effect; #2736 Patch 218: the player's weapon view (the held gun's FOV, sight distance toward revision 73); #2751 World reacts: more map things break, fly off or ring; #2753 wiki: sharp pictures for the index's Maps and Quests tiles; #2754 HUD short messages stay their time: Freeze Tag's reveal popups and Free for All's end message; #2755 Artifact Hunt: the clock and the wave show the same second; waves every 20 s; #2756 Rooms: a card on Military Warehouses drawn again (its map in the pool sent); #2758 Free for All spawns at the owner's picks: Fire Station 9 more, London (v0.32) 26 more; #2743 Rudnya (v0.69): rudnya-069d@11, decals at 0.69d's own size; #2757 Rudnya (v0.69) Free for All at native Rudnya's spawns; #2761 Military Warehouses: a private room plays its Free for All plain again; #2763 Freeze Tag's notices at the battery message's place and size (reveal popups, round and match results); #2764 London (v0.42) in Free for All at the owner's 20 picks; #2766 Upgrade window: a weapon's camouflage slot lists the camouflages, filled too; #2762 Patch 132: the game's own orbit once the player has the controls; only the spawn kept out of the body; #2767 Shop: Sell in a kit item's right-click menu, as in the inventory; #2768 build-content: London (v0.42)'s type rows cover its Free for All projects; #2420 Vostok Radar Station (v0.69): maps 258 and 259 (pack vostok-069d@6, lighting @19); #2765 Weapon bodies: weapon-modules@13, gloss and Fresnel by 0.69d0's own formulas; #2771 London (v0.42) Free for All: the loose pieces' indices follow the removed ammo crates; #2769 Station: Free for All at the owner's 60 picks too, and Racket only in open rooms; #2759 FFA: Pistols, everyone the same two pistol kits of one level band (10 % of FFA cards); the plain FFA's wiki plaque; #2770 Rudnya (v0.21) and Chemical Plant (v0.21) in Free for All at the owner's picks; #2773 build-content: Rudnya (v0.21)'s and Chemical Plant (v0.21)'s type rows cover their Free for All projects; #2716 Release: no world check; the self-test from the preflight on, URLs checked once; #2774 build-content: the memory budget, each map's grass world and its configs in the unmanaged arena; #2775 build-content: the dictionary and Vector Laboratory's projects compacted after the edit lists; #2776 wiki maps: the battery is the Protective device's mode icon; #2777 Maps tab: Vostok (v0.69) released before its top-down render, its minimap only. Without a server sha256 `311975751e0c173ee4995b0ce2a4a631f10110829e8d304573bf7205bf110df4`, with `--server=skhid.link:1234` `33a76881a148343043e23eaa3582890ae83ca3dbf80234b6ecc2e7b6371d2871`, the arena (`.srpx`) `a0f617b8e581f96f10f2e1ff04ebbbd746c993d2b48d0daf7deb1194618e6d88`. The ZIP: 19592859 bytes, sha256 `a66c6702e9a8b15c0d72b7d44dc77065c02341be0697ed79c6f8631b5a325de6`; the server data: sha256 `08a0d800b902b1a9c4c346b2c945b81a781d1f6f0c2cb1ae19b117c7a1293040`. Its content: `resources.db.patch_75` (1853274838 bytes, sha256 `3fbddfa4387c5453bf22b254573766424e6e2bb931fc2afc0647be4adf518050`) |
| Revision 76 | Released 2026-11-29 20:15 UTC (tag `026g-rev76`, `main` d8db98b). Shipped: #2781 wiki: Modes tile's Protective device icon, Maps' battery back, Vostok (v0.69)'s render; #2785 wiki: camouflages and decals; #2791 wiki camouflages and decals: the shelves alone; #2795 Collision view: the whole command only in a private room's match or a replay (patch 156); #2173 Crash reporter: players' dumps list the address space's regions and the threads' starts; #2807 Weapon view: its pictures decoded only while the window shows them; #2808 srp-069d 0.2.0: world host memory, map limit and room, bots_per_team, camouflage in the lobby; #2813 srp-069d setup: small machines also get the fit with max_matches = 2; #2815 Attachments: resolve a weapon config once while it is among the recent ones; #2810 Patch 222: the sun's shadows drawn again whole after a camera cut (School's terrain_06 sunlit after a jump); #2809 Patch 221: a material's own shaders, constants and textures (0.69d's water program for Cologne (v0.69)); #2415 School (v0.69): maps 257, 256, 299 and 116 (pack school-069d@2), level 27; #2817 Updater: the launcher's time left is of every patch still to come; #2793 Cologne (v0.69): maps 543-546 (pack cologne-069d@3, lighting @20), level 30; #2820 Patch 85: a loaded record's gun gets no user of ours; #2840 Per-PC stats for performance: which hardware and Windows builds our players run; #2838 Patch 223: the god rays worked out once a frame; #2843 Patch 224: the sky's forward stage copies the scene only for its models; #2846 Portuguese: four lobby texts that did not fit; #2841 Stats: a player's matches sort by their headings, both ways; #2832 World round trip: name patch 117's read-entry site with its check; #2833 Head clearance check: stub CreateFileA for the patches' log; #2834 Breath hit check: leave patch 180's sway-store site out of the original-bytes range; #2835 Sight view check: the scope view comes back by the switch's effective aim (#2707); #2844 Modification rolls test: expect the card values modifications.tsv's edit makes; #2848 Vostok layout check: Research's own entries where the edit list put them (#2751); #2849 v021d-weather: leave the day-and-weather overlays out of the day source; #2850 PvB end-to-end test: no free-for-all rows in the status; #2842 Bots' kits: the best players' different kits and a few lower ones, weapons apart; #2836 Rooms with bots: the maker picks the team size (6, 8 or 10 a side); #2854 Wiki equipment: how often each piece is worn; #2856 Wiki equipment: what a piece comes with, in its row; #2827 Voice chat: wall rays only to the players heard talking; #2857 Pilgrim set: pocket capacity on container and pants, ammo bags on the vest; #2828 Use prompt: the offer sent to the HUD only when it changes; #2858 Force Protein: weight limit +5 kg; #2859 Login server: an unknown request's line names the address it came from; #2862 Corpse shot: "колбаску" in 3% of the death sounds (death-sound-021d@7); #2861 Movement speed +6 % for everyone; gear's movement rolls +0.6..+3 %; #2831 Lobby icons: cut from the movie's sheets when first shown; #2865 Squads: late joiners play in a squad; a game started anew keeps its squad; #2863 Artifact-master: its holder's artefacts keep 90% per activation, not 80%; cooldown bonus off; #2868 Movement and protein follow-ups: release types, dictionary keys, card rounding; #2855 Rooms and bot matches: one kind each; a room with bots' results screen takes a drop card; #2867 Armour: rolled slow from bullets (vests), movement while aiming (boots), crouch-walk speed (trousers); patch 228; #2874 Patch 237: a draw's matrices without stalls (transpose and set_w, the same bytes); #2881 Admin-made accounts; sign-in user names as a type, connection limits; #2879 Patch 230: a sun cascade that did not move keeps its cache; #2825 Patch 225: btDbvt's ray walk with its stack on the stack (exact, sim thread -9 %); #2826 Patch 226: the IK solver's locator names without vsnprintf (exact, sim thread -1 %); #2870 Patch 136: the knot search four knots a try (exact, sim thread -1.5 %); #2871 Patch 234: the model tree's frusta from flat arrays, four objects a test (same objects, main thread -3.5 %); #2869 Squads: one state machine; a game gone from its match keeps its squad; a lone late joiner gets a squad id (T205, T206); #2882 Checks: v021d-weather is run by hand, not on every change; #2873 Patch 229: srp's own player modifiers beside the game's 68 (37 free, 29 the game's); #2888 World load: weapon ammo ids, magazine, fire-queue type and lamp history as the game holds them; #2889 re-kit: res_texture::create_shader_resource_view (0x3D0B80); #2887 Patch 252: a tick that starts the oxygen tank at every respawn; #2821 Patch 220: the frustum test of a box, four planes at a time, the same verdicts; #2822 Patch 235: aabb::modify without a branch per term, the same floats; #2824 Patch 233: the material effects cook frees the second array query_effects made for it; #2830 Patch 253: a Flash image's staging copy is let go once it is in its texture; #2884 Six quick places in all, the oxygen tank's among them; #2898 Training Camp: Team Deathmatch and Freeze Tag held out for now; #2903 Perk slots harness: answer a switch as soon as its shake is over; #2904 Fonts: every letter of our texts and names; Scaleform's missing glyph logged once; #2896 tools/check: a check keeps only its newest failure's work folder; #2829 Patch 137: texture streaming's bookkeeping only on the frames that read it; #2907 Patch 137: the pending removal walks the records by their own copy of the owner; #2926 Patch 126: a heap's usage counted from its free lists, not every chunk (the report's close spike 18-20 ms to 3.5 ms); #2917 Patch 182: a streamed texture with no free slot of its size gets a new one (blurred textures on Cologne); #2920 Patch 215: the motion blur no longer smears a scope in a strafe (the first person's motion vectors written whole); #2921 Patch 257: a replay's controls advanced only while they are shown; #2916 Patch 255: the frame rate limit with DirectX 11 too; #2927 A match with bots never moves rating; farm caps with two humans in it; #2908 File check: the lookups and hashes on a thread of their own; #2925 Bake completions: 1.5 ms a frame, 16 places, 256 saves pending; #2928 SCAR-H and G3SG/1 ammo: 30-round packs; #2894 Bots' body: the game's step (0.8 m) and steepest ground (55°); #2877 renderer-026g: the SSAO programs, and why their stripes are the engine's at any strength; #2929 Masks: face armour closer to the full helmets'; #2932 Level 11-14 armour sets: more armour, one identity each from the new built-in kinds; #2930 More Onyx and Spring: 5 each on the Schools and Chemical Plant and Fort v0.21; #2886 Lobby and match: any quick place on any quick key; #2934 Player vs Bots: drops and rewards up to level 11, pay share 0.35; #2935 Trousers: backpedal speed, a rolled kind of every pair; #2936 Body armour: rolled blast protection, explosion damage -5..-15 %; #2937 Boots: quiet steps, a rolled kind of every pair; #2939 Level 11-14 sets: the new bonuses built in; #2941 Exe patch 260: the engine arena 512 KiB, so a 63rd patch file does not end the game; #2940 Weapon view: one preview draw a frame, each picture decoded once while open; #2885 0.69d maps, one pipeline: rudnya-069d@14, vostok-069d@10, school-069d@13, cologne-069d@7, lighting@28, with exe patches 203 (#2914) and 240 (#2906); #2902 School (v0.69) and Cologne (v0.69): Blackout, Free for All and their site renders; #2911 Vostok (v0.69): Blackout and Free for All; Cologne (v0.69): Freeze Tag and Artifact Hunt; #2895 Cologne (v0.69) notes: the dark rooms and the white grass (stacked on #2853); #2905 Tap and hold key bindings: a key's hold is a second action (exe patch 258); #2938 Bindings: a key on two rows is greyed on both; #2943 srp-validate: a world's fields as a game writes them together; #2942 Lobby: the maps' loading pictures decoded only while the loading screen shows one (-105 MB of the Flash arena); #2948 srp-validate: an object may still name a player who left mid-use; #2535 Patch 261: mt_draw does not tick a player with no animation tree; #2946 checks.tsv: one tank-place row; #2944 Weapons fall to 70 % of their damage, not 60 %; VHS-2 full damage to 22 m; #2947 Camouflage atlas: six drawn and printed motifs (camo-atlas@6, 307 items); #2950 content_edit: an armour bonus cell makes a built-in list the piece lacks (build-content stops at armor.tsv); #2945 checks.tsv: one tank-place row (tools/check refused the manifest); #2951 Quick keys (#2886) follow-ups: srp-validate's clippy, the lobby and presets tests; #2952 hold_keys: clippy (patches-crate); #2953 Stale tests: lamp-authoring's paths, wiki-browser's power steps; #2954 release-scripts: build-content's stand-in names its own compacted configs; #2949 Patch 167: a hit a re-simulation makes again keeps its mark. Without a server sha256 `c96227b0b1423474b0333c25522582027912d3c08a5e265a0d1ee082432ee516`, with `--server=skhid.link:1234` `32a52ed75fe0f3e096033a195b64289d044c71d866bf97f487c9acf4c692a18a`, the arena (`.srpx`) `f8b8da45e28ef095d816257191a98fdce231c0fd95c8c513e55f5108c46df268`. The ZIP: 19669675 bytes, sha256 `c0af5261075a984cd4df2221f91ed8841e08af0aeda29569af41c5c7f52db0b6`; the server data: sha256 `efb0da72cc819c0a35f31d12f142e71397846d599732dee6e6e4ed0b6b8bf6e2`. Its content: `resources.db.patch_76` (867044329 bytes, sha256 `303fe347b1518ab6557ce3883d530aca6ff73219638a461d2896288315e51931`) |
| Revision 77 | Released 2026-11-30 13:14 UTC (tag `026g-rev77`, `main` 6e854d8). Shipped: #2958 Patch 228: movement while aiming held off (rev76 desyncs); #2959 Hotfix: the new armour kinds' best rolls in gold; the hud's artefact power change drawn whole; #2961 Give the Zarya 4N oxygen cylinder one ammo bag; #2962 Add Belarusian, Polissian and Kashubian embroidery camouflages; #2965 Add Horo and ENA cloth decals for 10 million silver each; #2978 Restore aimed movement bonuses and synchronize shared Spring movement; #2983 Give the MP7, P90 and Vector distinct roles against heavy armour; #2988 Extend the 9A-91 full-damage range to 25 m; #2987 Show Artefact Master bonuses and align movement rolls with their card values; #2989 Show WALLS % on the player leaderboard and weapon stats; #2980 Reduce per-frame animation, collision and UI work and speed bot decisions; #2994 Reduce bullet simulation and collision costs during automatic fire; #2998 Add Ahegao Brushstrokes camouflage; #2999 Add grenade throw-time rolls to gloves; #3001 Build the Maps page from revision 77 and earlier HUDs. Without a server sha256 `d30273ca3d1af0cede79da9cb44ebfda8de5d0fa2b17abb64cc6f59d1cf44b3a`, with `--server=skhid.link:1234` `d53b2b78b153d7bf1e5325d0e963339e45d8c4abed5d4208eeb2ac5aa3619d60`, the arena (`.srpx`) `9e89d25c77147eecdd81743393561d9bedf018a087b7c312daca580aa824b056`. The ZIP: 19672280 bytes, sha256 `ae0991cb5011f00ba98b7e81c7aa9a034a4c459ab742b33de346056a418a2d2a`; the server data: sha256 `9d4301dafde4f5e9a169d8deba98dd2da337df7e3efabafc11001017207c4ab3`. Its content: `resources.db.patch_77` (99328732 bytes, sha256 `b26e6d8f0546cc32701fc7d74320a2224d9397b4016ae8096c26b4c9451a070d`) |
| Revision 78 | Released 2026-11-30 14:18 UTC (tag `026g-rev78`, `main` 8c240bf). Shipped: #3005 Retain Scaleform thread commands while queued for rendering. Without a server sha256 `d8e210248ead45f1fad004da3788afafe3240537713d117154df51ddff06c614`, with `--server=skhid.link:1234` `361d7a920a3dd0b39979e1cf35fddb90eed153ebce9f1cc52d2c26c54c38a82a`, the arena (`.srpx`) `aea6e261998c3bc4b2addfd3e3b7ddf70f0cf7b5e07e4188fe0439b2757c1c2e`. The ZIP: 19672450 bytes, sha256 `0116271079f64fa44a1828e8c21f788e5856b63be4fc0de73e0ae90f6e0c51dd`; the server data: sha256 `9d4301dafde4f5e9a169d8deba98dd2da337df7e3efabafc11001017207c4ab3`. No content patch of its own |
| Revision 79 | Released 2026-12-01 11:24 UTC (tag `026g-rev79`, `main` 6917424). Shipped: #3012 srp-069d 0.2.1: lobby fixes and world host memory and CPU; #3014 Restore factory silencers and port 0.69 weapon firing sounds; #3013 Reduce repeated work in the HUD, streaming, visibility, footsteps and shader constants; #3015 Smooth third-person turns and sample animated hit shapes at bullet crossing; #3017 Check the last WoW64 memory block before sizing startup arenas; #3018 Avoid the initial heap allocation in compound convex sweeps and record allocation profiles; #3019 Port retail room acoustics and keep movement audio independent of visual contacts; #3024 Plant the feet and smooth the knees during standing turns. Without a server sha256 `9e9ddf4216a7b6c17674491570da11815133edca4ba98c74ad34da5526fb898e`, with `--server=skhid.link:1234` `b909abd2d9d3ed580ef14921ec8a09913466192c9c2bfc54ed50d8daf3d2b775`, the arena (`.srpx`) `1fa44a321630b6f1af325fdf5358363f89c5ebece37ddc3dcf72dbe1a61ec76f`. The ZIP: 19708338 bytes, sha256 `cf29423e1208176818d3f253c84b67375ed2afd390be54d35881f6ff3fb9e0b9`; the server data: sha256 `dd473739eab3019ae743edbe84b1d92ab0a497380644c3932959f40a31b31b3a`. Its content: `resources.db.patch_79` (740701541 bytes, sha256 `6870cf1d12ae236239a7e2d598c0eec353742948d37b6fc10db186ff44483388`) |
| Revision 80 | Released 2026-12-02 09:44 UTC (tag `026g-rev80`, `main` ee1fa06). Shipped: #3033 Stand the third-person body on its turn axis and drop the planted step; #3031 Rooms: the lobby's own always-open "FFA-only" room; #3036 Weapon camouflage: projected from the model, one size on every part (weapon-decal-uv@8); #3032 Weapon camouflage: the whole gun is painted, on every gun (weapon-modules@21, weapons-069-camo@7, patch 44); #3038 Sprint clips as revision 78 had them: no throwback after a sprint press; #3044 Movement loops in step with the forward run; #3046 Patch 272: an aim held into a round-by-round reload does not end it; #3050 Patch 273: no view snap at a sprint's or a jump's start and end; #3041 Patch 271: the mouse read from raw input, its DirectInput device never acquired; #3054 Patch 274: a held trigger climbs shot by shot; a weapon's own recoil values; #3055 Patch 275: borderless fullscreen with a flip-model swap chain; #3056 Add Initial D, Gold Ship and Agnes Tachyon cloth decals; #3057 Wiki camouflages: the drops as original and new ones; #3059 Raw mouse (patch 271): a match's pointer can move; pinned only while playing; #3058 Patch 275: under any DXVK the engine's swap chain; #3060 build-content reads a rotate_clip's files; the aligned loops named one by one; #3061 Warmup and death camera: no drag while the main menu is open; raw mouse: buttons let go at a focus change. Without a server sha256 `c0ea7fe93f4e921e715dfa20071ba60017a3254bfddc382a5ef605dea83b945d`, with `--server=skhid.link:1234` `8d4c17517e34c9658ebbae631d9ce8d7dc10edd5d5b48e09608da96f41e14041`, the arena (`.srpx`) `9f261849f988addcf56c653a4945d49cc6189128153cee818a9e4e469bfdc03f`. The ZIP: 19716007 bytes, sha256 `95891cbe10d9fb9b0cab99edc3af2132518ea2ea2d27da74b671287cf68699e9`; the server data: sha256 `3502a53a6c6c7b2f89ab898a99657a21ac392da7a1de7ae5436914cb717752a6`. Its content: `resources.db.patch_80` (498773788 bytes, sha256 `f46140e849266421f7fc44079b8f464f0dcefec4fa8095df937d6f545cd08a53`) |
| Revision 81 | Released 2026-12-03 00:10 UTC (tag `026g-rev81`, `main` 3d32798). Shipped: #3065 Publish revision 80 player notes in English, Ukrainian and Russian; #3063 Document the default live release workflow; #3067 Restore retail default camouflage textures for ported armour; #3068 2xTAA: stop weapon-edge ghosting and retain detail during pans; #3071 Reset oxygen tank state on replayed kit changes; #3070 Wiki simulators: the custom gun's fields say what they do; #3066 Self-test after rev80: two wrong vtables.tsv vtables, check 46 with the main menu's exit; #3077 Keep Freeze Tag thaw movement deterministic across rollback; #3078 Stabilize contact shadows beside thin rails during camera rotation; #1411 Room chat: match all-chat kept, last lines at match start, no joins/leaves; #3069 Keeper helmet (closed) and the lobby's visor switch (1820, keeper-closed@6, patch 276); #3082 re-kit: base_player's vtable and apply_new_input's exact early-outs; #3085 Patch 167: key a bullet by its id (hit markers still shown through walls); #3089 Content: the exoskeleton helmets with a knit neck under them (exo-helmet-neck@1); #3087 Patch 175: a wall costs a bullet less, k = 1 - q³(2 - q), never above the original; #3081 re-kit 0.26g: the input merge's half adds and the relayed-times list's allocator; #3079 Desync capture: no limit a match; a game whose split healed cools down 15 s; #3091 Full Recovery replaces Supply Pocket; Metabolism 3 × 0.5 s; faster regeneration; #3103 Regeneration pace: body to 50 % in 8 s, pain 4 s with the full build; #3086 Match server: resync at once on a disagreement that stands on a relay the game missed; #3102 Patch 277: a buffer's bytes go into the geometry pool without a GPU wait; #3104 Calculator: Full Recovery, and bonuses with a half percent; #3105 FFA: Catch the Battery (mode 19); #3106 Catch the Battery: the Unicorn check of patch 270; #3107 Wiki decals: Skhid's pictures on a Premium shelf of their own, not on Flags; #3088 Lobby: possible modifiers beside the modification and upgrade windows; #3092 Lobby search: the bonus words from BonusOrder.tsv; #3097 Derived tables made at build: lobby module/copy/second-sight tables, calculator mod icons; #3096 Texts: numbers of the game data from the game data; #3110 Content type check: regeneration_timeout may turn float; #3111 New account: Metabolism 3 points, as its three ranks. Without a server sha256 `bc91a1b8023ddcd5789e820d369bbcb573871740a0f0d89f332a0099ca863783`, with `--server=skhid.link:1234` `179dfeeef1b8a5358cbb3a4aba4eeb9f8d6f2f68141fcae1ed7a0fddadad58bc`, the arena (`.srpx`) `14d2b312ce24ae9c4d71803bff069a6473f7bfdf018dc8e7b973e2e9517e27a7`. The ZIP: 19726797 bytes, sha256 `a997ea66d8d603197196f17b86c3f86df92934035226edf9215658eb5e353a24`; the server data: sha256 `05edc54e46e3d4a2fc469326a7eec4d478cee673cf209c1f60d467d9579ab9d8`. Its content: `resources.db.patch_81` (119712517 bytes, sha256 `b4426326c08aa0368a95cb3888ea640d9a9cb7702e04ee32a221f097222e2a0f`) |
| Revision 82 | Released 2026-12-03 08:29 UTC (tag `026g-rev82`, `main` 58ec440). Shipped: #3084 Resync: a patched game's world carries its replay (patch 277); #343 Player vs Bots for every level: tiered bots, top players' weapons and skills, stuck fixes, no farming; #3117 Dockerfile: copy flake.nix and flake.lock for mapdata build.rs; #3108 Camouflage atlas: twenty more tiles (camo-atlas@9, 331 items); #3124 re-kit 0.26g: main's rows back after #343, with #343's own rows; #3119 Regeneration +10..+30 %, Rations nerf; backpacks roll backpedal speed and blast protection; #3120 Backpacks: rolled back armour (+2..+8 on the back hit box); #3121 Backpacks: ammo crate refill time, a rolled kind; #3122 Regeneration delay: its own icon (cross + clock, modifiers cell 31); #3123 Backpacks: a rolled regeneration becomes ammo crate refill time of its grade; #3125 Medkits: yellow heals all pain, green gives the painkiller's effect after its heal; #3126 Drunk: the painkiller and the green medkit's painkiller effect at once; #3127 Camouflage atlas: the sourced tiles only (camo-atlas@10, 323 items); #3128 Overdose: painkiller + green medkit effect at once costs 20 intoxication a second; #3129 Catch the Artifact: mode 19 plays Artifact Hunt's artefact; #3130 Lobby: gold for the best roll from the built data, not a hand table; #3131 Player vs Bots: the drop every time again, but none for a score of 0; #3133 2xTAA: a still view is steady again (temporal-aa@3); #3135 Mode 19's description says its 180 seconds itself (content build stopped); #3136 Mode 19's rule crate takes no Cargo dependency: the bots' built maps keep their names; #3137 re-kit: Bullet shape vtable slots as byte offsets, ret_cleanup in decimal (the exe self-test passes again). Without a server sha256 `a4198778692c75ed8c7843ae526ccbc14910ac4aa472a9ea1eacc23149e91281`, with `--server=skhid.link:1234` `112f71a1aa155619f9e37ee339c9171c86d6285c64e4853f3ae7d603f7f08cb5`, the arena (`.srpx`) `68dc0683e18b4b93e5e6734bf6cc1dee5d8f8676efed4ef6360a4ecab54e765b`. The ZIP: 19736797 bytes, sha256 `a6723090e896b87d6510eb3f4496178d7b63d019258e1df9a0c7d796d6b62fa1`; the server data: sha256 `fe82578a69ea9309abd21152e34761ea788a2acfce94042adcf76bc798c7f01e`. Its content: `resources.db.patch_82` (103843032 bytes, sha256 `c080eacd00ee152d5c81e7e715f05e6bf430dd4365a5280adc6d727206d96a4a`) |
| Revision 83 | Released 2026-12-04 13:39 UTC (tag `026g-rev83`, `main` be48cd1). Shipped: #3143 fix(bots): isolate thread-local FALLS_CLOSED across concurrent maps; #3144 match-server: poll concurrent bot matches across worker threads; #3145 lobby-server: cap PvB team size via SRP_PVB_MAX_TEAM_SIZE (default 8); #3146 PvB slot protection: anti-AFK, zero-activity kick, cooldown, reward floor; #3147 Isolate PvP from bot matches via async non-blocking bot workers; #3148 Site: FFA versions by their share, plain first; #3141 Medkits: the orange one heals all of the pain, the yellow one half again; #3140 Calculator: built-in regeneration in the healing section; #3149 Pilgrim vest, container and pants buffs; #3153 Three grades a rolled kind; #3156 Lobby: the Regeneration box shows when healing starts and how long it takes; #3152 Catch the Artifact: the mode notice in each account's first three matches; #3150 Catch the Artifact: always one artefact; #3159 Three grades: the leftovers of five (a test, wiki tests, comments, notes); #3160 Settings: Names on minimap; #3161 Black Market Medkit: heals 10 % of the arms and legs; #3155 Sell duplicates: what it sells and keeps, in a tip on hover; #3157 Release: checks in parallel, the site and content builds from their caches, the image cache out of /var/tmp, a precheck; #3162 Stats: a public match counts with 2 players; drop the history note; #3158 Freeze Tag: thaw progress falls when nobody thaws, never resets; #3154 Wiki: supplies page (medicines, boosters, grenades and traps); #3163 Wiki weapons: how many kits hold each weapon; #3166 Quiet steps +12 %; bot-match drop chance defaults to 1; #3167 Changelog: revisions 81 and 82; #3168 Wiki browser check: the Supplies page in the index; #3171 Kill feed: one line a death (patch 281); #3172 Stats: record 2-5 player matches, recount past ones once; #3174 Reliability removed from the game; #3173 Reroll: offer every choice there is, up to three; #3175 Wiki: a value and its unit stay on one line; #3170 Wiki index: five tiles a row; #3169 Weapon balance audit: tests over the data, a check row; #3176 Premium copies that are their plain item retired; the shop's bundles gone; #3134 Overdose: the first dose loads nothing (notes, re-kit rows); no fix; #3139 FFA: Arms Race (mode 20); #1615 Starting release.sh authorizes the release; #3177 Give four backpacks distinct supply and recovery bonuses; #3178 Restore the Black Market Medkit’s original limb healing; #3179 Simplify My room and show wider map previews when voting; #3180 bots: fix skill-1.0 aim error inversion, SMG range floor, and 40+m burst tails; #3181 Fix Arms Race promotion, loadouts and widescreen timer. Without a server sha256 `13b99fa2685656afffc6f832c3b0f9ee5c53ff2a427d81c62db3b09f4aad18bb`, with `--server=skhid.link:1234` `1bf75e59ce36cd9eafc5cdffd6bd7929ec0b65db172af77e111a575d62d486d2`, the arena (`.srpx`) `21c4b8e743a5b71afb6344ad5cd00f3845210f22c1618fd53f558e6c2054a26c`. The ZIP: 19752650 bytes, sha256 `c4c6e6ee272aae43fc2cb4237b808ba0361351cec0930b584621040df948fe52`; the server data: sha256 `4ccb86526cb5570d8901442f2234b8e74a2507b941dccb18652476703121b6c4`. Its content: `resources.db.patch_83` (106780992 bytes, sha256 `77d08ee0a056b201bf4ae08080307feace87e76ef2087abbe3e6f8be47a10ff5`) |
| Revision 84 | Released 2026-12-04 19:00 UTC (tag `026g-rev84`, `main` 13e7be2). Shipped: #3183 Fix late joins after an Arms Race weapon promotion; #3184 Reduce Pilgrim armor by one point and add 1 kg to the pants; #3185 Keep Possible modifiers in place when pressing Change; #3187 Give the Pilgrim vest one built-in ammo bag; #3186 Apply lobby actions locally and predict item rerolls; #3188 Restore Pilgrim armor and give the Zubr set +2 armor; #3189 Shorten the orange Medikit heal to 2.5 seconds; #3190 Show the oxygen quick slot only when the kit has room; #3191 Enable back armor rolls on all vests and update equipment bonuses; #3192 Give the Duty exoskeleton set +2 armor; #3195 Explain Borderless and Vertical sync in Graphics settings; #3198 Reduce medkit weights and show exact weights on item cards; #3199 Fix the Freedom exoskeleton energy costs label; #3205 Pilgrim pants back to 4 kg, Pilgrim vest 15 kg; #3206 Machine guns: 15 % less recoil; #3207 Veles helmet: aiming time -10 % (was -8 %); #3208 Keeper helmet: 70 armor; Keeper mask: explosion damage -15 %; #3210 Every gun's kick 30 % smaller; #3209 Aiming 10 % faster on every weapon; aiming-time bonuses 6/7/8 %. Without a server sha256 `6ca72e64454663cb3d0ba4bfd8aa7081a824ffbf102a16254fe2dd2b98ee916c`, with `--server=skhid.link:1234` `4cdb4c5ee428cdde21e3e7a4e0de06327892457a71a393075f691c9ce3a97e6f`, the arena (`.srpx`) `f5bfaf54552b00ec5596f6b44f11ec03d1e47349edee4f4a4bb9718da3292f1c`. The ZIP: 19754549 bytes, sha256 `1ceaccca385b5ca4be4e278156f5d39a5ca577dfde5d7d6b9078f0e68cee470c`; the server data: sha256 `043295c2c2fc5699f2631659fb343a462e0cf16893093b546fb03934fb706ef3`. Its content: `resources.db.patch_84` (95688027 bytes, sha256 `e0b03b585fd6c98f27463c440df04552d5f4755b8f5d3edcec87db2f0465a5be`) |
| Revision 85 | Released 2026-12-05 13:44 UTC (tag `026g-rev85`, `main` 524c81f). Shipped: #3223 Bot maps: the fastest bot level in 1 % steps; release.sh --no-bot-data names the maps Player vs Bots loses; #3225 Lobby: no guessed item id ever sent to the server (stash map bought from the results screen); #3222 Artifact Hunt: no 1.9 KB copy of the hunt per apply_modifier (sim thread -0.5 %); #3220 Patch 137: the streaming records' memory asked for a few records ahead of their update; #3212 Declare the oxygen quick slot hook's second way out; #3213 Sprint to shot: what the delay is (the sprint clip's fade-out, at most 300 ms); #3221 Patch 291: with TAA the copy_rewrite pass draws straight into the TAA's input (one full-screen copy a frame fewer); #3215 release.sh: the slow independent parts at the same time; #3227 tuning/mod.rs: the grid step's re-exports one item a line (fixes sorted_use after #3223); #3211 Performance readout: what limits the frame rate, on the match hud (patch 285); #3232 Stats boards: a map taken out of the game data is on no board by map; #3230 Arms Race: a rollback takes back the copy its pick had; #3235 Lobby: a whole inventory again rebuilds only what changed (the freeze at Change and at upgrades); #3226 Lobby card: a place for the Freedom exoskeleton's energy line; #3239 Pickup: a rollback's animation tree bound to the gun in hands; #3242 Patch 294: the lobby movie given what an inventory answer changed, and its calls timed (SKHID_LOBBY_TIMING); #3252 Arms Race: level 3-5 kit, medkit first, three-part ladder, drawn ammunition; 4x scopes rarer and overloaded kits relieved (Roulette too); #3263 temporal-aa@4: the same 2xTAA picture at less cost; #3268 Exe patches: the arena's limit 0x320000 -> 0x340000 for patches 286 to 307; #3236 Patch 293: newer instructions where the processor has them, chosen once at the start (frustum test in AVX2 first); #3237 Patch 134 in AVX2: shader constants compared and copied 32 bytes a step; #3219 Patch 271: the raw mouse a block of GetRawInputBuffer's a frame, no empty peek (a poll's cost no longer grows with the mouse's polling rate); #3243 Side state: the audit of what patches keep outside the world, its homes, and forced rollbacks in a replay; #3269 Hook tests: a cpu stub for simd_variants() (the self-test since #3236); #3251 Patch 307: grass culling walks the grass tree only as far as its caller keeps patches (exact, ~0.17 ms/frame); #3270 Updater: one route a run for every request to the site; #3246 Patch 297: the particles' turbulence update in Rust, the game's floats; #3247 Patch 298: the particle emitter's box grown in SSE lanes, the same floats; #3248 Patch 296: a bone's layers mixed from the animations that reach it, found once (same floats); #3249 Patch 299: a quaternion's six sines and cosines in one pass, two angles at a time (patch 136's floats); #3240 Measure performance: a launcher tick, a file a match, a summary to the server (patch 286); #3271 Chat: each kept line has its place; a match shows only its own, room and general keep 100; #3273 Lobby: a worn oxygen tank keeps its icon in the back slot; #3277 Attachments window: every attachment that fits, the unowned ones as shop tiles, bought into their slot; #3276 New accounts: preset 1 at level 15, preset 2 at 10, preset 3 the MP7; 100k silver; #3278 Information window: another player's pockets drawn with that kit's size and skills (patch 308); #3274 Lobby: an armour change shows on the character already there, its idle untouched (patch 300); #3281 New accounts: the grant as before, with the owner's changes on top; #3283 Site build: a --with patch the release already lists with the same bytes is that row. Without a server sha256 `92593530d84b4bb839c563016ff98e34762c89f6cde0758b19560814129f5c25`, with `--server=skhid.link:1234` `bdec08a39ae6d791a68850f35cf71e9feacddb5eb566609a8b55c1fa6943b2fe`, the arena (`.srpx`) `256896b50febec9535492dcbf456f679fc40b5a98055e1a46d33ab22296c30e1`. The ZIP: 19800289 bytes, sha256 `b5233dce6ad9a68a9805d5a87178d166fd47af04d1aaeecb226100ea602d52cf`; the server data: sha256 `320059af969444bb958e3544d56ac68340554e8f7c5026203db6aa2682a807b3`. Its content: `resources.db.patch_85` (99148185 bytes, sha256 `432aefd76b79e61e0de1086906c3878190724d07fb0d510c65715027d9433386`) |
| Revision 86 | Released 2026-12-05 18:11 UTC (tag `026g-rev86`, `main` 7ff2e07). Shipped: #3293 No gun kick: every weapon's kick times 0. Without a server sha256 `66d30b7149d1a4033a77c4f675315d86897d9302a53fa408ee82c3fef4479f8a`, with `--server=skhid.link:1234` `80816d892673c9924e96c94e41e5c03382529ae06a0353544bf1feb6c990660f`, the arena (`.srpx`) `256896b50febec9535492dcbf456f679fc40b5a98055e1a46d33ab22296c30e1`. The ZIP: 19800691 bytes, sha256 `5d0620a5d67229d6ab53bcb35e5637decffebbd8e33607940bd16bc257aea058`; the server data: sha256 `1f5f4dd2e49aa4af34e516eccddbb6528fb5a0af758729fbdd2443a18b27d783`. Its content: `resources.db.patch_86` (692956 bytes, sha256 `775292053f9d42e04cb57b0cecd19505eaa2b589d9c9d932fad59446725d65e0`) |
| Revision 87 | Released 2026-12-06 06:03 UTC (tag `026g-rev87`, `main` 18c178a). Shipped: #3296 Bots: live bug-hunt fix waves 1 and 2; #3299 Patch 271: while the cursor is pinned no click reaches another window; the log tells a mouse that stops; #3253 bots tallies: the SMG yardstick follows #3180's 40 m floor; #3254 bots stand-in traps test: the enemy that walks onto the trap is alive; #3241 Bot maps: release rebuilds through the grids' job memo (srp-build-maps SRP_GRID_MEMO); #3255 Desync capture: a split's sides wait for the reports that decide them; #3300 PvB: keep a match 30 s for its last player who timed out, so it can come back (SRP_PVB_REJOIN_S); #3294 Bot maps: a shared cache of built files on the 0.26g host over ssh (srp-build-maps, srp-map-cache); #3303 map-cache: gc stops on an unreadable claim; memo-built grids stay local unless asked; gc evicts old sight names; #3267 Grid memo: sites for the narrow jumps, risers and windows; keys by site body fields and job windows; #3306 Patch 271: capital letters again: the polling thread reads its queue at every poll (the block read removed); #3260 Bot maps: fixed fastest bot, grid-only reuse in release builds, narrower SRC_GRID and grid key inputs; #3307 0.21 maps: the fill lights of Artifact Hunt and rain/evening Free for All drawn by 0.21's rule; #3289 Patch 300: a kept lobby player stays on the profile it was made from (rev85 lobby crash); #3305 Lobby: Equip whole set in an armour piece's right-click menu; #3308 Patch 156: collision players and collision artefacts; #3310 Body armour rolls +1 ammo bag; #3313 Lobby: the Freedom suit's energy costs in gold (the most a property that does not roll gets); #3312 Patch 309: a weapon hidden while aimed leaves nothing in the scene (the floating weapon after a match); #3295 Bot maps: file keys without code fingerprints, a guard check, and relabel instead of rebuild; #3317 release: the bots' built maps under main's file names (the relabel of #3295); #3315 The rolled ammo bag stacks with built-in ammo bags; #3318 Bot maps: relabel only grids and sight trees, and only when the old SRC_GRID is this binary's. Without a server sha256 `d058eec15449c3195c4a6b31689b232920c34ba1eb5c90133919f35e0f85a079`, with `--server=skhid.link:1234` `e54c004e70591c03ea32f1a7d62fc10181a64d7d55d022202664da84ad7d1a1f`, the arena (`.srpx`) `8c9f66a3d7d7a3c89b8ebd150da513aa1e855d803f77a90ac26399bf22f58278`. The ZIP: 19805472 bytes, sha256 `19dfc18fea37297c260cf47878f5e1daf7030f5fb0e4e5e1b368d34d63b5a3fe`; the server data: sha256 `29e00a9ae5c9f88a4bb64e2ab57c47091c9effcd1bb6a6a3fffec79749772fb1`. Its content: `resources.db.patch_87` (85351968 bytes, sha256 `b9c15a9f36b9c924253c36dc95b7b3ee506cdff64018b8f3a88cf34bd68ce32d`) |
| Revision 88 | Released 2026-12-07 08:28 UTC (tag `026g-rev88`, `main` b74cc70). Shipped: #3309 Chemical Plant v0.21: the anomaly's liquid keeps its colour at a distance in rain; #3319 Bot maps: a relabel or a build refuses a built dir or staging path that is not a folder; #3301 mapdata: grid builder profile (SRP_GRID_PROFILE) and four exact flight cuts (-15 % build time, identical grids); #3325 Item menu: Equip instead of Apply; #3324 Equip whole set: sets as the shown names say them; the set's back piece by name; #3343 mapdata: kept rests replay their queries' box on a hit (memo marks); #3321 mapdata: memo sites' item windows made in parallel (memo floor -45 %); #3345 srp-grid-query seed-cache: a release's built grids put in a bench grid cache; #3341 Patch 156: collision fill fills round shapes (artefact places, players' hit shapes); #3314 A match made for one place plays at once: no 20 s wait alone (patch 310); #3335 Gloves: chambering speed, a rolled kind (+8/+9/+10 %); #3351 survarium: clippy -D warnings clean (write_srp_block's arguments, two clones in a damage test); #3357 memo floor: walk.link a cell wider, rim re-anchoring through the press sites, walk.bridge memo site; #3363 srp-build-maps: several maps at a time on one job-thread budget (SRP_BUILD_MAPS_JOBS); #3382 Release 88: release/rev88 into main; #3384 Server image: carry the English texts the web server includes. Without a server sha256 `3e9bcee888a2319f5a344942a515f838ac8339806fa48a8f4bc3785d57540c00`, with `--server=skhid.link:1234` `c2daf2a160c1cbff4e812809e70ebf8f8e14411336027468059bb38294c4d44f`, the arena (`.srpx`) `55af6f4ab1f65ee34758713c41ac443848bf2277d309a70dc2283fd9e0cf7f24`. The ZIP: 19860469 bytes, sha256 `a85d099000de3036078d1e8f85d88736b3616202428bd2c8f6f88733b39bff0e`; the server data: sha256 `e47fdb24017b7cc6970137d1d5eed409faa51fa9ed85b5b86758516b992b4a99`. Its content: `resources.db.patch_88` (1571761528 bytes, sha256 `bd9d24122fad25461b1d7773e57573aac5ba9d8fef29cfd5f2e7105974f6be6d`) |
| Revision 89 | Released 2026-12-07 19:56 UTC (tag `026g-rev89`, `main` 0989036). Shipped: #3386 /admin: one-line short cells, one account lookup, chat mutes list; Account, Bots, New account off /admin; #3387 Admin pages: mark addresses of known VPN and hosting networks; #3388 Admin pages: the country beside every address; #3392 Equip whole set: a set's back piece by its tier when its name says no set; #3394 Site kits: rank colour on the name only, cards that fit, module icons, built-in and rolled apart; #3391 Release: fetch the country table in the preflight, keep the image build offline; #3390 Names: no premium mark on items, here or on the site; #3389 Lamps: London (v0.42)'s evening dims a broken tube's room probe; #3393 Patch 282: a carried idle gives the new weapon's hands the old player's targets; #3397 Armour sets as data: one table of every set, one reader (replaces #3375); #3396 Notes: the plain exoskeleton's failed default camouflage cooks are harmless; #3372 Patch 300: a cook is hurried to its end, not for 3 s; the timing says a player's cooks after its skin; #3395 Patch 300: a click's player never waits for one made ahead; the players kept are the weapons nearest the pointer; #3398 Patch 282: a player made ahead keeps the idle through its first tick's selection; #3399 Speedruns: switching the mode keeps the map; selects on one row again; #3376 Lobby: an armour set on its pieces' cards and under the kit's weight row; #3377 Armour sets on the site: a line a set on a player's Equipment tab, a Sets table in the wiki; #3383 mapdata: three exact cuts in the grid builder (flight prefixes kept, step 3 with bounds, a clip's root kept); #3402 Lobby: computed numbers without float tails (speed tooltip's -8.2%); #3405 Speedruns page: title says the runs are bot matches; #3407 Artifact Hunt: the carrier's glow on his body, not at his feet; #3401 Pay bonuses roll: silver on guns, experience and faction reputation on body armour and trousers; #3403 Pilgrim container: artefact power restored 0.08 %/s; #3410 SOCOM 16 magazine 20; Vepr-12 dispersion 0.8 as the Molot; #3404 Own camouflages: the weapon in its paint as their lobby icon; Appearance lists only what fits; #3400 Lobby: an inventory row's card built once the pointer rests on it; #3408 Catch the Artifact: the carrier's glow on his body, not at his feet; #3411 Ash-12: 12.7x55 at 410 m/s, 30 rounds a pack; #3409 Armour set bonus: a mark left of the helmet, its bonus on hover; #3415 Heavy armour set: +1 item depth; one kit layout for every caller; #3413 Embroidered Flag of Ireland named apart; German received experience; #3412 Rename armour and loadouts: same window, rules and patch as the weapons'; #3419 Bots' accuracy per match: the game's bullets and hits at humans and at bots (logging only); #3421 Bots' accuracy follow-ups: presses in a VecDeque, the check leaves out places that changed hands; #3416 Speedruns: records on top, their holders linked with their clans; #3414 Armour sets: srp's own modifiers as set bonuses (Heavy armour, Nomad); #3406 Lamps: a broken tube's room gives way to a lamp-free stand-in (no tint, no band); #3418 weapon-kit check: the Sets tables and the camo_paint icons its harness lacked; #3380 Release 90 (no new content): one resources.db, made by the updater of a player's own files; #3423 Pilgrim set: +1 artifact container; #3422 Keeper of the Artifacts: London's client_objects counts after its lamps; #3426 Server image: copy the set bonus mark the web server includes. Without a server sha256 `b2d7855b652faf2b375b266d7b83c3d068935ec29c263ff219c9749622b2fbfa`, with `--server=skhid.link:1234` `bcafb0946536aa1919a6b14ed5797727e3feb0480507cb5d4efdcaec2ccfd1ff`, the arena (`.srpx`) `1cd10cec47500fae1467defe25a9fabc181084d94ae58fd70ccd65a3473c4042`. The ZIP: 19915073 bytes, sha256 `9d38b22b4e45ddb3fd56bbd76a091be9abe17ee4c0daf4551131b7ea777757c2`; the server data: sha256 `156571547ab2273dbce9661b634164685214644517c2f593f39e5bb543d95fda`. Its content: `resources.db.patch_89` (161331680 bytes, sha256 `500147b7f830f1b6650b84e55a8ae1dcea916421ad6193ece2412352474747a1`) |
| Revision 90 | Released 2026-12-08 01:57 UTC (tag `026g-rev90`, `main` 2da0fb4). Shipped: #3433 Skills window: builds row under the title, branch tabs above the tree; #3431 Armour sets: each set's own mask, a covered slot as its piece, the best copy on Equip whole set; #3432 Possible modifiers: rows by type, a gap between groups; #3434 M4A1: hip-fire spread 25 % lower; #3429 Lobby idle: a cross-fade gives the new weapon no hands (PKP, pistols); #3436 Make camouflages and decals one 30% drop group; #3437 Speedruns: columns that stay put across every switch; #3438 Site: link to the source on GitHub on the home page; #3440 Premium armour retired: each look the plain piece's own camouflage; #3439 FFA: Pistols deals armour of levels 1-5, as Arms Race draws its kit; #3441 Armour looks @2 and the M4A1's spread type: the content build passes; #3443 Players page: favourite weapon in place of the rating; the rating removed; #3444 Wiki: each map once, its versions inside it; #3425 Site: pages and files gzipped, weapons' pictures as files, equipment cards laid out near the view; #3448 Speedruns: how long each record's holder holds it; #3447 MP7 with the MP7A1's factory silencer; MP7A1, Legend and Dusk as paints; Vychlop's built-in gone; #3442 FFA-only room: a vote of eight, every free-for-all version once in the wiki's order; #3445 Damage calculator: a shot sequence; #3446 Weapon paints' glow: six paints draw 0.69d0's emission (weapon-modules@32, weapon-decal-uv@16). Without a server sha256 `ccb3b856d1c6378a74ca4ee47d6b20d07423f0517f284bdd4f6020aa41a9ed70`, with `--server=skhid.link:1234` `d95f59b3fb28381a1b02f84b055ed097dbfe290164f65cc209a1f4d279e9a91d`, the arena (`.srpx`) `96885f7032ec6606e96fd8685074883a98ad7e9814043e8cdc26d8b3ce5b3d80`. The ZIP: 19916804 bytes, sha256 `96d0aac676a8a2011f27510c62774d5c89e0e48738e0bf452b383dd33e4754c3`; the server data: sha256 `9b9f6f563ae2eff297b67ccf43b2576c25e86d1320ba14d278477b95f8cf7d76`. Its content: `resources.db.patch_90` (104776620 bytes, sha256 `f9366fdf80145d9096bce2fe6e1141ba56402ed7553562cb6224e5d58a7d2b15`) |
| Revision 91 | Released 2026-12-10 06:38 UTC (tag `026g-rev91`, `main` 2c0fdcd). Shipped: #3450 Players page: the favourite weapon's icon in the game; #3451 Weapon rolls: stopping power +6/+7/+8 % in place of damage; #3452 Weapon rolls: wall penetration +8/+9/+10 % in place of armour penetration (patch 317); #3458 Pain into the head x1.5; #3455 The oxygen tank never takes a quick key; #3454 Patch 318: a match's world keeps 512 input events and 128 inputs a place, not 27; #3462 Trousers roll stamina loss from hits -15/-20/-25 %; #3457 Sun shadows: no dither that changes at every step; cascade rims mixed (patch 341, pack sun-shadow@1); #3464 simulation_changes.tsv: one next row; #3463 12.7x54 PT: a support round (wall penetration +30 %, stamina damage x2, chambering 25 % faster; patch 342); #3466 Calculator: a kept state that names a retired item no longer breaks the page; #3468 Armour cards by zone: a line a zone where a piece's zones differ; #3469 Admin page: its own links, flat tabs, readable game logs; #3470 Admin page: sign-ups a table, short hashes; #3471 File check: every match also checks its two Flash movies; #3472 Executable report: the hash is told whatever the file's size; #3456 Patch 319: a join of the engine's tasks that cannot return while a task of the list runs; #3460 Patch 343: the view depth in 32 bits; the occlusion's bands no longer slide over walls as the camera turns; #3465 Wiki: a formulas page; #3483 Armour rolls +1/+2/+3, back armour rolls +4/+5/+6; #3476 Potent Painkiller: time only, +2.5 s a rank, no protection; #3479 Oxygen packs: their weight limit and energy cost bonuses count in a match; #3486 Wiki formulas: numbers from their sources, held to the exe patches; #3488 Wiki formulas: aim, breath and sway apart, one name a slot, steps in plain numbers; #1777 Exe: no section both writable and executable (.srpx code, .srpxd data); #3485 Player icons: a frame's moves set on the movie's markers, no ActionScript call a frame (patch 321); #3490 System info: the game install's own id; #3467 Graphics options: hints on every row, rows that do nothing out, Lighting and Shaders merged (patch 344); #3459 Patch 327: streamed textures one mip ahead (no blur-then-sharpen while walking); #3491 Alt: Resistance on isolation with Courier in the kit; #3475 Missing textures: no texture the live data asks for is missing; #3478 Lobby bonus order: rows for stopping power, wall penetration, stamina loss from hits; #3477 Item cards: each bonus line says what it does on hover; #3481 M4A1: hip-fire spread x0.5 (was x0.75); #3461 Overdose: nothing reduces its hit; its own look in the picture and a heartbeat; #3495 Arena: its limit 0x380000 (main had 4,388 bytes left); #3474 Toxic Smoke's tick parses a kit's skills only when it may have Toxic Smoke; #3494 TAA accumulates: steady while walking and turning (temporal-aa@5, exe patch 347; capture bursts); #3493 Texture filtering: 16x by default, 8x to choose (patch 348); the TAA hint for #3494's resolve; #3496 Wiki: no shown/total counter on the weapons and equipment pages; #3487 Weapon cards: weapon-stats.tsv writes every line (M4A1 hip-fire spread); #3492 Self-test: the Rust code's stores may go to its own sources' data and state; #3497 Notes: other players' bodies jump at rollback corrections, the animation is per frame; #3498 SOCOM 16: damage 0.47, penetration 0.8; #3500 Site kits: item cards close like the site's others; armour cards show their stat lines; #3501 Player weapons: under 50 kills sort after the others by a rate; #3499 Patch 326: a sun cascade's cached casters found by a table, not a walk of the frame before's list; #3503 History: retired copies made their plain items once; #3502 simulation_changes.tsv: the next row says each change once; #3480 Patch 286: the match summary arrives from matches played to their end, and says what limits a full match; #3505 SOCOM 16: its own 7.62x51 M59 round in packs of 20; #3506 Patch 266: no hit pose at a whole step's start; #3511 temporal-aa@6: the hands, the gun and characters are not drawn twice; less smear in motion; #3512 Hints: no text field property Scaleform does not have (the thicknessSet warnings); #3513 Missing textures: no material switch turned off (the crash on Tarakanovsky Fort in rain); #3504 mapdata: built-keys.tsv re-recorded (#3425's dev profile sections move the digests; no built file changes). Without a server sha256 `b8c1ff7853c62b59fafd014f299a9daffcd9f738168bd8d11b0cba86205e6fa7`, with `--server=skhid.link:1234` `9637e98b46bfcc16c04f8d25922c5139ea1674711ca963f506305d84a95c3387`, the arena (`.srpx`) `b9ef63a09f6c30879ebc3e9334adcb645bba4daa1be0abeaaade9145ea2a1f74`. The ZIP: 19934316 bytes, sha256 `fbe5fd9b1b989ef3d568ba91c08e16f6640a9e4cb868dba9074026613c43d345`; the server data: sha256 `b8323ff3836d5775c9a41a92023dee4059f69a478c81d7cdd98d648d9c5e95d5`. Its content: `resources.db.patch_91` (109056166 bytes, sha256 `c6bde727b347bb06cefb2d1c3f655688705db5dbd5b5b1e4358d0f3e28d25bd8`) |
| Revision 92 | Released 2026-12-11 06:01 UTC (tag `026g-rev92`, `main` cce02e2). Shipped: #3514 temporal-aa@7: what is drawn over the world without depth is not smeared; #3517 SOCOM 16: hip-fire spread as the Vychlop's (multiplier 4); #3518 SOCOM 16: recoil as the SCAR-H's; #3516 Camouflage atlas: real names and Ivan's pictures for 42 camouflages (camo-atlas@16); #3519 Wiki: the formulas page's last six cards fill again; item lists in proportion; the calculator's open list is opaque; #3520 temporal-aa@8: 2xTAA as sharp as revision 90, still steady in motion; #3521 Bots: goal loops, Cut searches, stuck walk links, human lanes (bot-fix branch into main); #3522 build-content: the SOCOM 16's hip-fire factor may be a float, as the M4A1's; #3533 bots tests: the collect scenario checks the take's ask of the drive (press_on_meet), not a press of the play's own; #3535 bots: refactor Phase 0, proof gates and safety net (no behaviour change). Without a server sha256 `f39d476252af67a577bb5b62962de120d22e7788ca22be8c81c621640d0e4831`, with `--server=skhid.link:1234` `eb04ab54c87e080ecd958cea00b2cfcf20a620052f866f80999bb6476d77628d`, the arena (`.srpx`) `b9ef63a09f6c30879ebc3e9334adcb645bba4daa1be0abeaaade9145ea2a1f74`. The ZIP: 19935977 bytes, sha256 `28ea591ae2688496439abadb311ece08c68cf4162971cd64ed58f2bd70c8dcf4`; the server data: sha256 `54f8bf8c3b0821fa48d43c9d7190f79ef951345755d698ec7874c22fa2b68a83`. Its content: `resources.db.patch_92` (93832230 bytes, sha256 `58338d4a8d32e861bde4d6e31c605f53dcdb083c38199f1d8fec1046509aa08c`) |
| Revision 93 | Released 2026-12-11 15:28 UTC (tag `026g-rev93`, `main` e516ac0). Shipped: #3543 Patch 349: the combined skin's name says each worn item's model (a piece's own camouflage draws another); #3544 Quick-key checks: run the game's own bindings and walk (hold-keys, quick-slot-activity); #3550 Patch 70: a baked texture is never streamed from a file that is not there; #3509 Remove capture_rig.py, a stray copy of capture.py from #3493; #3553 Wiki formulas: no "null" in a card's result (Fall, Overdose, Zones); #3541 bots: refactor Phase 1, one mode seam (ModeRules, has_homes split, mode keys, HUD ledger; no behaviour change); #3507 Patch 349: Reduce input lag with either renderer (0.69d0's Minimize input lag); #3545 Patch 326 notes: stack depth, replay equality and timing; #3555 capture: the test's waiting pose has its burst step (the patches crate's tests compile again); #3551 A resync's clock margin is its line's own, not 100 ms for every line; #3556 bots: the goal check's crossing test keeps its walk with the zones on all match shut, per start region; #3554 Antialiasing: the "2xTAA" choice is named "TAA"; #3552 Fast captures: session games, rests ended by events, the runner's capture class; #3547 Design note: clocks stay synchronous; a late input is bound by its game's own line; #3546 re-kit: the tracer slot of the bullet manager's engine (0.26g); 0.69's clock steering, controller tick and melee hit; #3558 Late inputs measured against a bound, not acted on; #3563 Settings: Reduce input lag with either renderer, a row of the Graphics tab; #3561 Patch 351: an own input after a long frame goes on the current tick and is sent; #3565 No vignette on match maps: the shade at the top of the picture no longer moves over the walls; #3562 Note: resyncs after line loss, and a history deep enough to put a game right; #3564 Patch 353: a game keeps 21 states of its world, a second, not 11; #3566 Patch 354: a late relay is played at its tick while the game keeps a state before it; #3567 VSSK Vychlop: penetration 0.72, VPS x1.1 (VPS as armour took it before the armour rolls were lowered); #3578 The PT's bonuses on its card; Alt with the kit's round; #3580 Weapons roll stopping power +12/+15/+18 %; the formulas page shows what it does; #3579 12.7x54 PT: chambering speed +50 %, muzzle speed 540 m/s; #3582 Pierces row with the weapon's wall penetration roll, computed by the lobby; #3430 Bot maps: a query's parts and faces in the order of their content, not the trees'; #3583 bots: a route search's open list comes from a thread-local pool, cleared, and goes back when the search ends; #3584 Add optional 3D supersampling with native-resolution HUD; #3585 mapdata: built-keys.tsv re-recorded (#3521, #3535 and #3556 move SRC_TACTICS with match-time code; no built tactics file changes); #3586 Read packed animation fields in contiguous windows; #3587 Port Close Combat for Free for All with 50 spawn points; #3588 Supply the Close Combat overhead render for the release website; #3589 M4A1 adds 0.7 dispersion per shot; #3435 Bot maps: memo jobs keyed by what they read (read-set keys); #3592 simulation_changes: one next row; #3621 Revert #3430 and #3435 for release 93 (re-merged after it). Without a server sha256 `472af1920e3da1fc2545d7b16350e7a5a03fcce3b7fad6f0cc70cc6292b56531`, with `--server=skhid.link:1234` `8eab02a8c61e5f345f92e0798081406bd3d919e28a3ce546dba514f60ab4cca7`, the arena (`.srpx`) `c1b0ade5feeda4c7f5a221f918d58b5710d7e13bfd0a96a3b4c0a376fd8794b7`. The ZIP: 19949685 bytes, sha256 `4fbb349a57c9f85382349c8504e7625f8b762e5bd151e63bad03215f018da4c2`; the server data: sha256 `f5bc2b5edaadf43441a23ecfd125cc86bc126335f97088893b31284b05104398`. Its content: `resources.db.patch_93` (299733069 bytes, sha256 `672ca74988947eb2220e7538a3e70863f378bb32ec710bb1c831e4d88803f490`) |
| Revision 4 | Revision 3 with patch 10 (a start with a Documents folder the game may not write to). **In the players' download since 2026-10-13 15:36 UTC.** Made as the download is, it differs from the revision 3 exe (`ac947abd…6d7b`; without a server `eedc5b5c…cf0d`) in the four bytes at file 0x35F0B, two bytes of an address at file 0x8410C8, the revision byte and the PE checksum, and in nothing else (compared byte by byte). The built exe was started in both situations of patch 10, not past the sign-in screen, before the release; the first sign-in with revision 4 on the players' server was logged three minutes after it. It plays together with revision 3 |
| Revision 3 | Revision 3 is revision 2 with patch 9 (the battery rule). **It was the players' download from 2026-10-13 12:22 to 15:36 UTC** (the rows below are the downloads so far): it and the revision 2 exe differ in the 13 bytes of patch 9, the revision byte and the PE checksum, and in nothing else (compared byte by byte). Its rule was run outside the game (`run_battery_rule.ps1`). Eight sign-ins with revision 3 were logged in those hours; whether one of them played a match to a team's last battery was not looked at. A game of revision 3 or later and an older one part at a team's last battery (patch 9) |
| The players' download | `Survarium-0.26g-srp-files.zip` of skhid.link (and 026g.skhid.link), since 2026-10-13 15:36 UTC: 6 793 103 bytes, sha256 `29b2ac002a1787c1352d021065f18a87ea5caa66fb16298c8e603a5347416bb4`, 23 files, made by `make_client_026g.py --pack-zip --server=skhid.link:1234 --localization=english` of `main` dbd70f0 with `--bugtrap=` naming the build of `client/bugtrap` that had been run in the game (that DLL does not build to the same bytes twice). It differs from the download before in two files: the game exe (sha256 `ae3ddf43f38eecb9e5080b10aa6b8397ce5dbed0f133b381461c82cb17329f25`, patch revision 4: patch 10) and `bugtrap.dll` (39 936 bytes, sha256 `9e3295c1312854c455c474e1dbd457b0a792b5ae406ff0b55d3b19b4f2fc4353`: the start-up notice of `client/bugtrap/README.md`); the other 21 files are byte for byte the same. Built twice: the same ZIP. Checked after the replacement: `/api/client-files` and `/download` of both names give this sha256. No restart: nothing on the server changed |
| The download of 12:22 UTC | 2026-10-13, 12:22 to 15:36 UTC: 6 788 856 bytes, sha256 `a63842de812d0d8057f1d357795f02e4176a1e9ff022742bde24f020988da9a9`, 23 files, of `main` 78070c5. It differs from the one before in five files: the game exe (sha256 `ac947abd212d05f3172035967076517f057019b9e1499be06c28b622baf36d7b`, patch revision 3: the battery rule), `updater_skhid.exe` (93 184 bytes, sha256 `6502180e038fe384451adb5216100072a9e985e2eae1014c541a113baef60d8e`: it installs the original game for a new player), `7zr.exe` (new; 602 624 bytes, sha256 `256feca8e274e5da655e2a284fabafd9f554365eb164862089dacd4e8276d282`), `README.txt` and `LINUX.txt`. An updater with the ZIP before installed took the five files at its next check |
| The download of 10:30 UTC | 2026-10-13, 10:30 to 12:22 UTC: 6 440 522 bytes, sha256 `efccf0ce1f36a8bf0ec21b6751c4094d5cdf777cc1b03968d69f975697d9cd13`, 22 files, of `main` 3d6ab12. It differs from the one before in the launcher's ten local pages only (the original artwork, a Discord link). The first release that reached an installed launcher by itself: an updater with the ZIP of 09:50 installed took the ten files at its next check |
| The download of 09:50 UTC, the first with the launcher | 2026-10-13, 09:50 to 10:30 UTC: 6 293 491 bytes, sha256 `adb90bccf0254bc2c9fbc8710ffaa9152f95948fd46dcb96a390e04124cc0c4f`, 22 files, made by `make_client_026g.py --pack-zip --server=skhid.link:1234 --localization=english` of `main` 4a68dc7 with `--bugtrap=` naming the `bugtrap.dll` of the download before. It is that download with the launcher (`launcher/README.md`) added: `launcher_skhid.exe` (4 735 488 bytes, sha256 `9110bf7526794d73c2d3713f61b509c526dd8d442e442ca5e08db77427b97d38`), `updater_skhid.exe` (79 360 bytes, sha256 `0ae3c3463b95073fe29797d87dd2ffda3be911832fb489ffb1b9daec299949fd`), `updater_skhid.url` (`https://skhid.link`), the ten pages of `launcher_skhid/`, and `Skhid.bat` and `Skhid.sh` beside `game/`. The game exe (sha256 `30e928dd…4883`, patch revision 2), `bugtrap.dll` (`3d8190b3…1d57`) and the login certificate are byte for byte those of the download before; `play_skhid.bat` is too, and `play_skhid.sh`, `README.txt` and `LINUX.txt` have the launcher in their texts. From this download on the launcher keeps a player's Skhid files the same as the ZIP the site offers, so a release is: build the ZIP, replace the file |
| Checked, the launcher | 2026-10-13. The same build made for the test server (it differs in the two addresses only), over HTTPS with a real game folder on Windows 11: unpacked over a fresh copy of the game it added 20 files and replaced two (`bugtrap.dll`, the certificate); the first start took the ZIP once and changed nothing; a second ZIP put on the server, differing in the launcher, its pages, `updater_skhid.url` and `README.txt`, was installed at the next start (13 files, the launcher replaced itself and came up again, 2 seconds in all; of 58 files in the folder 43 were untouched and the other two were the updater's own state and log); PLAY started the game, which signed in and reached the lobby. This download itself: taken from the site, unpacked, and `updater_skhid.exe check` run in it (the ZIP fetched, 22 files right, nothing written but its state). Not run: Wine; a Windows other than 11 |
| The third download | 2026-10-12 21:20 UTC to 2026-10-13 09:50 UTC: 4 918 126 bytes, sha256 `fa73afa4c897dd099acd88021576b3fc173ae7c0b6b917e2795b318a6a05ff48`, seven files, made by `make_client_026g.py --pack-zip --server=skhid.link:1234 --localization=english` of `main` 955e37d (English is the language the launchers start the game in; a player changes it in `play_skhid.bat` or `play_skhid.sh`). From 21:10 to 21:20 UTC the site had the same zip with `ukrainian` in the two launchers (sha256 `4ac6ecf61c2869fb3c8587a89e7f020c55de79f8641cf5ef854b1a1b87b2e8fc`); every other file is the same in both. Its exe is the full section patch with that address inside it (patch revision 2, 12 895 352 bytes, sha256 `30e928dd3c19a25452293c11be5e0bc85fdcacbbe0b957941a1e34c7be944883`); `bugtrap.dll` is the Rust crash reporter built that day from the same commit (32 256 bytes, sha256 `3d8190b377a7534b76f7c21f99d95106abafdf91dc342a7ad034db0cd52f1d57`); beside them `play_skhid.bat`, `play_skhid.sh`, the login certificate, `README.txt` and `LINUX.txt` |
| Checked | 2026-10-12: the exe differs from the one of the download before it (revision 1) in the ten bytes of the missing-server hook, the revision byte, one relocation entry, the 67 bytes after the upload code (the stub and the address) and two header fields (the checksum and the section's size), and in nothing else (compared byte by byte). An exe from the same tools with another address inside (it differs from this one in the address and those two header fields only) was started with no `-server` option, signed in to the test server (logged as patch revision 2) and began a match there; the exe of the download itself was started with no option and came up. The crash reporter: one crash made on purpose in the game on Windows 11 gave its dialog and a dump that reads as a proper minidump (191 MB: it holds the game's data segments). The Linux launcher was not run by us. **`bugtrap.dll` cannot be made again byte for byte**: a second build of the same source gave another sha256, so the file in the download is kept, not rebuilt |
| The second download | 2026-10-12, 18:43 to 21:10 UTC: 4 871 691 bytes, sha256 `16eb1f23c99d5d73c5228c168021c58adff5e0ebf3d543984f916b416cef9528`, four files; its exe is the full patch of revision 1 (sha256 `3c7d7bf0195db000f0c6dc81e57fa15a50decec4fa0c0ea5494f361f91049c9d`), which the revision-1 tools gave byte for byte. A game with it signed in to a local server (logged as patch revision 1) and played a match. Revisions 0, 1 and 2 play together: none of the differences is in what a match computes (by the comparison of the bytes; a match of a revision 1 and a revision 2 game was not watched) |
| The first download | 2026-10-12, until 18:43 UTC: exe sha256 `166d25bcc49f6e1b83fc0d85c25e822c85c7284d4d846143358ca2f28bd31ddf`, the full patch without patches 6 and 7 (it says patch revision 0). The revision-1 exe differs from it in the one byte of patch 6, the six bytes and one relocation entry of patch 7 and the PE checksum, and in nothing else (compared byte by byte). The two play together |

## The files

| File | What |
|---|---|
| `patch_026g.py` | Builds the patched exe from the original. Python 3, and for the arena gcc (`-m32`), GNU ld and NASM 2.16 (`nix develop ./srp-026g`). Holds `ARENA` (the `.srpx` blocks and their sources), `INSTALLS`/`CALLBACKS`/`INSTALLED_VTABLES` (every installed function's model) and the checks of both (arena and call shapes, above; `docs/notes/client_patch.md` 0.3, 0.4) |
| `snapshot_upload_026g.asm` | The source of the upload code (nasm) |
| `snapshot_upload_026g.section.bin`, `.hash-mismatch.bin` | That code assembled, for the two places it can go; `patch_026g.py` reads them. Assembling the source again gives the same bytes |
| `late_join_026g.asm`, `late_join_validate_026g.c`, `late_join_runtime_026g.c`, `late_join_install_026g.c`, `late_join_runtime_026g.h` | The source of the late-join code (patch 11): the hooks and the game's calling conventions in assembly, the checks of what the server sends and the bookkeeping in C |
| `late_join_026g.section.bin`, `late_join_026g.section.json` | That code built, which `patch_026g.py` reads, and beside it where the C functions are that the assembly calls and what built it (gcc 13.2.0, GNU ld 2.41.90, NASM 2.16.01). The same tools give the same bytes; another C compiler gives other bytes that do the same, so the file is kept, not rebuilt for a release |
| `late_join_026g.py` | Builds those two files (`--write-bin`), says whether they are what the sources give on this machine (`--check-bin`), or builds an exe straight from the sources for work on the code. Needs nasm, a C compiler for x86 and GNU ld |
| `check_late_join_026g.py`, `test_late_join_runtime_026g.c` | Checks of the late-join code: the first runs the patched machine code on made-up objects (needs Unicorn 2.1.4), the second the C bookkeeping under the sanitizers |
| `check_fov_026g.py` | Runs the original and patch 22's camera projection, the game's matrix builder included, and compares the matrices (needs Unicorn) |
| `check_grass_sort_026g.py` | Patch 146: runs the grass sort's `__linear_insert` on a near tie in the original (it reads before the array) and the patched exe (it sorts) (needs Unicorn) |
| `check_probe_tiers_026g.py` | Patch 203: runs render_environment_probes' loop over School's tiered probes, the probes made with the game's own tie-breaker, in the original (the constants @25's programs read the falloff from: scrambled by the tie; Rudnya's cylinders as revision 75 draws them) and the patched exe (the tiers' runs, each tiered pass's exact code and side width, the rest the original's bytes) (needs Unicorn; the `probe-tiers` check) |
| `check_empty_shot_026g.py` | Patch 148: runs `on_shot_event` with a spent queue in the original (it reaches the assert's report) and the patched exe (it returns), and with a round queued in both (they fire it) (needs Unicorn) |
| `check_fov_lod_026g.py` | Runs patch 40 (a model's LOD and screen factor at a wider field of view are the original's): the projection's k at several settings and zooms, the game's select_lod and screen factor of the original and the build on made-up models (needs Unicorn) |
| `check_use_scan_026g.py` | Runs the original's use scan and the build's (patch 23, the Rust `use_scan`) on made-up ray hits; `--against <exe>` requires another build (the asm patch 23's) to answer every case the same (needs Unicorn) |
| `replay_seek_026g.asm`, `replay_seek_026g.section.bin` | The source of patch 26's code (a replay's seek empties the weapons' sound queues) and that code assembled, which `patch_026g.py` reads. Assembling the source again gives the same bytes |
| `default_server_026g.asm`, `.section.bin`, `.hash-mismatch.bin` | Optional default-login-address stub, appended to the snapshot cave; source and assembled code for both placements |
| `make_client_026g.py` | Makes the players' overlay folder or ZIP: patched exe, Rust BugTrap DLL, certificate, start file and README; with the launcher, DXVK 3.1.1's x32 DLLs (`winetricks dxvk`'s set: d3d8, d3d9, d3d10core, d3d11, dxgi) in `game/binaries/x86/dxvk/` (its release archive and DLLs pinned, downloaded once into `~/.cache/skhid`; `../docs/notes/dxvk-option.md`) |
| `play_skhid.sh`, `LINUX.txt` | Linux Wine/DXVK launcher and instructions, included in the generated folder and ZIP |
| `play_skhid_mac.sh`, `MACOS.txt` | macOS (Apple silicon) launcher and instructions, included in the generated folder and ZIP: downloads a pinned Wine (athei/wine-build `cx-26.3.0-8`: CrossOver 26.3's sources, msync, DXMT) and SWTOR on Mac's raw-mouse Mac driver once into `~/Library/Application Support/Skhid`, laid out as `Survarium.app` (games category, `LSSupportsGameMode`) so macOS Game Mode applies; runs under Rosetta with the engine's x87sidecar off (it desyncs); `Skhid.sh` runs it on macOS, `Skhid.command` from Finder |
| `stale_dll_026g.asm`, `stale_dll_026g.section.bin` | The code of patch 25 (the sign-in reports a stale `shell_32.dll` in `%TEMP%`, a file one known cheat leaves behind) and that code assembled for 0xE00 of `.srp`; `patch_026g.py` reads the .bin |
| `check_stale_dll_026g.py` | Runs patch 25's check on made-up machines, loaded as is and rebased (needs Unicorn) |
| `mount_patches_026g.asm`, `mount_patches_026g.section.bin` | The code of patch 27 (the game mounts each `resources.db.patch_<n>` over `resources.db`) and patch 49 (it stops at its start without a patch the exe requires) and that code assembled for 0x400 of `.srp`, its state at 0x800 of `.srpd`; `patch_026g.py` reads the .bin and writes the required patches' bitmap into its copy. Assembling the source again gives the same bytes |
| `check_mount_patches_026g.py` | Runs patch 27's two hooks and its code on made-up game folders, with no patch required and with patch 49's required patches, loaded as is and rebased (needs Unicorn) |
| `forward_scroll_026g.asm`, `forward_scroll_026g.section.bin` | The code of patch 28 (the transparent effects scroll as in 0.29, `scene_slomo` bound to 1.0) and that code assembled for 0xB00 of `.srp`; `patch_026g.py` reads the .bin. Assembling the source again gives the same bytes |
| `replay_link_026g.asm`, `replay_link_026g.section.bin` | The source of patch 29's code ("Watch replay": the lobby's link starts the updater) and that code assembled, which `patch_026g.py` reads. Assembling the source again gives the same bytes |
| `check_replay_link_026g.py` | Runs the original and patch 29's link callback on made-up links (needs Unicorn) |
| `shared_upgrades_026g.asm`, `shared_upgrades_026g.section.bin` | The source of patch 30's code (one upgrade on several items: taking it off names the item) and that code assembled for 0x700 of `.srp`, which `patch_026g.py` reads. Assembling the source again gives the same bytes |
| `check_shared_upgrades_026g.py` | Runs the original's and patch 30's upgrade-window drop and the `83 46 01` / `02` answers on made-up inventories with one upgrade on several items (needs Unicorn) |
| `kit_change_026g.asm`, `kit_change_026g.section.bin` | The source of patch 31's code (a kit chosen before the match starts is played at once) and that code assembled for 0xEC0 of `.srp`, which `patch_026g.py` reads. Assembling the source again gives the same bytes |
| `warmup_look_026g.asm`, `warmup_look_026g.section.bin` | The source of patch 31's camera before the start (while the kits are shown, a drag turns the warmup camera and the wheel moves it, as the lobby's character view) and that code assembled for 0xD40 of `.srp`, its state at 0xE20 of `.srpd`, which `patch_026g.py` reads. Assembling the source again gives the same bytes |
| `death_camera_026g.asm`, `death_camera_026g.section.bin` | The source of patch 46's camera on the death screen (a drag turns the view from the corpse's eyes; the wheel does nothing) and that code assembled for `.srpc` (0xA429000), its state at 0xE60 of `.srpd`, which `patch_026g.py` reads. Assembling the source again gives the same bytes |
| `warmup_keys_026g.asm`, `warmup_keys_026g.section.bin` | The same patch's buttons: one held from before the start (a drag of its camera) is not the player's until it is let go, and that code assembled for 0x9A8 of `.srp`, its state at 0xE30 of `.srpd`, which `patch_026g.py` reads. Assembling the source again gives the same bytes |
| `warmup_limits_026g.asm`, `warmup_limits_026g.section.bin` | The same camera's end of a drag and its limits (the lobby camera's: distance 1.5 to 4.6, pitch within 60 degrees) and that code assembled for 0xA98 of `.srp`, which `patch_026g.py` reads. Assembling the source again gives the same bytes |
| `read_order_026g.asm`, `read_order_026g.bin` | The source of patch 33 (the order of the archive reads is a strict weak ordering) and that code assembled at 0x10BCC0, the 0x1A0 bytes of `hdd_manager_sorting_predicate` it replaces, which `patch_026g.py` reads. Assembling the source again gives the same bytes |
| `check_read_order_026g.py` | Runs the original's and patch 33's predicate, with the game's own path, string and offset helpers, and the game's own sort on made-up read queries over several archives (needs Unicorn) |
| `rust/patches/` (`src/suicide_key.rs`, `src/suicide_key.toml`), `hooks_026g.py`, `port/equiv/suicide_key.py` | Patch 34 (the commit_suicide key kills one's own player), the Rust framework's example: the patch module and its hook TOML (a `[[hook]]` naming the site `input_builder.spot_query`), generated into the block `patches.code`; and its spec for the port-only equivalence gate. Until the framework, NASM at 0x980 of `.srp` |
| `rust/patches/src/system_report.rs`, `src/system_report.toml`, `src/vostok/system_report.rs` | Patch 227, system info: which hardware and Windows builds our players run, for performance work (CPU, GPU, RAM, monitors, Windows build, Wine, language, time zone, hashed hardware identifiers, a per-PC id, and the game install's own id; the raw values are not sent), read once a run on a thread of its own, client-report kind 5, logged with the match connection in the match server's `logs/system.log`. See [system info](../docs/notes/memory-report.md#system-info-client-patch-227). |
| `rust/patches/src/file_check.rs`, `src/file_check.toml` | Patch 218 checks archive indexes, map vegetation and sampled character appearance files. The match server writes discrepancies to `logs/resources.log`. See [file checks](../docs/notes/file-check.md). |
| `rust/patches/src/vostok/`, `engine_026g.tsv` + `fields_026g.tsv` + `sites_026g.tsv` -> `raw_026g.rs` (`engine_026g.py`, at every build) | The framework: `raw` (generated: a typed handle per kind with its fields, the functions typed by them, each site's typed registers), `vostok` (the safe API over those handles and the hook system), the patch modules. `docs/notes/rust_patches.md` |
| `sites_026g.tsv` | The game sites the Rust patches hook, by name: each a VA, a kind (call/splice/...), the callee it uses and a short note. A patch names a site; the addresses live here, not in the patch (`docs/notes/rust_patches.md`, "The design principle") |
| `spot_026g.asm`, `spot_026g.section.bin` | The source of patch 38's code (a spot's hit on a battery's body spots the battery) and that code assembled for 0x7C0 of `.srp`, which `patch_026g.py` reads. Assembling the source again gives the same bytes |
| `check_spot_026g.py` | Runs the original's and patch 38's input apply (the spot and its wait, the player's tick's countdown) with the game's own spottable code of players and batteries on made-up ray hits (needs Unicorn) |
| `artefacts_026g.asm`, `check_artefacts_026g.py` | Patch 54: a Spring's passive and active take aim time from its config and its active takes the bullets' slow away, a Lifebone's active fills every body part's pool, one press fires every ready artefact of its kind; the arena's block `artefacts.code` (linked by `link_026g.py`); its check runs Spring's loader and links, the modifier getter, Lifebone's active and the action with the game's own code on made-up artefacts, and the press through inventory::action and Spring's own enable/disable_active (needs Unicorn) |
| `check_artefact_glow_026g.py` | No patch: the artefacts' first-person glow is the content pack `artefact-glow` (`../scripts/artefact-glow/make_pack.py`, `../docs/notes/artefacts.md`). Runs the game's own effect code, in the original and the build: the particle cook's `view` (0x25A86F) on the pack's composite, the first- and third-person presenters' constructors (their particle presenters' views 0 and 1), the particle presenter's handler 0x2AC400 (an activation plays an effect only in the presenters of its view), the whole chain from player::set_effect_presenter and game_effect_player's dispatch 0x2DE3A0 and the artefact's effect calculator 0x313640 (the effect ends when the artefact is no longer active) (needs Unicorn) |
| `rust/patches/src/blackout.rs`, `src/blackout.toml`, `check_blackout_026g.py` | Patch 65 (a prototype): Blackout, a battery match with no interface, the teammates' markers kept and their names on Tab, the player's input on Tab as in every mode: five `lohook`s at sites of its own (`sites_026g.tsv`); its check runs each from the game's code before the site on made-up objects, the original beside (needs Unicorn) |
| `check_suicide_key_026g.py` | Runs the original's and patch 34's last action call of the input builder, with the game's own event buffer code, on made-up input handlers (needs Unicorn) |
| `check_tab_list_026g.py` | Runs the original's and patch 39's refresh of the scoreboard's rows (update_ui 0x23B421..0x23B477), with the game's own list code of initialize_match made again, on made-up huds whose places enter and leave (needs Unicorn) |
| `check_tab_self_026g.py` | Runs the original's and patch 43's end of game_world::on_activate, where the hud gets its player's name (the Tab list's own row gold), on a made-up world with the journal off, recording and played back (needs Unicorn) |
| `check_weapon_show_026g.py` | Runs the original's and patch 91's weapon::on_show and the next weapon::draw's scope (add and remove of the aimed sight, the game's own) on made-up weapons, aimed and not, first person and not, no optic, a red dot and a full-screen scope, with the renderer's in-scene byte kept (needs Unicorn) |
| `check_weapon_hide_026g.py` | Runs the original's and patch 309's weapon::on_hide on check_weapon_show_026g.py's made-up weapons, shown idle and then drawn idle or aimed, in first person and once the network client let its player go, no optic, a red dot and a full-screen scope, was_visible 1 and 0, with the renderer's in-scene byte kept and the log's bytes (needs Unicorn) |
| `check_match_objects_026g.py` | Runs the original's and patch 311's pvp_match_core project step (the respawn, gather and vi_spawn rules' own steps through their vtables), its unload's entry and on_inserted on made-up matches sharing one project (a rejoin): the original's on_inserted reaches the old match's destroyed respawn point or freed victory-items container, the build's inserts each object once (needs Unicorn) |
| `rust/patches/src/weapon_view_options.rs`, `src/weapon_view_options.toml`, `src/attachments/view.rs`, `src/vostok/weapon_view.rs`, `check_weapon_view_options_026g.py`, `check_attachments_026g.py` | Patch 219: the player's weapon view kept in user.cfg (`srp_weapon_fov`, `srp_weapon_fov_aimed`, `srp_weapon_fov_scope`, `srp_weapon_fov_world`, `srp_sight_distance`): patch 161's lens scaled by them or off (the world's projection), and the hands' aim alignment moved along the eye's line toward revision 73's eye (`hands_ik.aim_alignment` after patch 172, `hands_ik.aim_aligned` at the call's return); the Settings' Gameplay "Weapon view" window (`../flash/main_menu/src/SrpWeaponView.as`); its checks run the registration and the Settings' call, the lens and the alignment beside the original's with the aim offset moved (needs Unicorn; `tools/check hud-options`, `tools/check attachments`; `../docs/notes/weapon-view-settings.md`) |
| `rust/patches/src/additional_camo.rs`, `src/additional_camo.toml`, `src/vostok/skin_cook.rs`, `check_additional_camo_026g.py` | Patch 217: an additional model whose `additional_models` entry has `camo_available: true` takes its item's camouflage (the exoskeleton bodies' legs, exo-camo@2): one lohook at the end of a kit slot of the character's cook (`skin_cook.item_done`, 0x20563D) gives its record the item's camouflage layer, the bake flag and a name of its own, and bake_decals bakes it; its check runs the cook's additional models, the slot's end and bake_decals' loop in the original and the build, and a broken build (needs Unicorn; `tools/check additional-camo`) |
| `rust/patches/src/skin_models.rs`, `src/skin_models.toml`, `src/vostok/skin_cook.rs` | Patch 349: the character's combined model is asked for by a name of the worn items' dict ids, and every request of one name gets the model made first; an armour piece's own camouflage (the looks of the retired premium copies, 3400-3459) draws its piece as another model under the piece's dict id, so the piece with it and without it were one model, whichever a game made first. One lohook at the end of a kit slot (`skin_cook.item_done`, 0x20563D, after patch 217's) adds the item's model to the name (`M` and eight hex digits of its `base_model`'s hash) |
| `rust/patches/src/scaleform_temp_target.rs`, `src/scaleform_temp_target.toml`, `src/vostok/scaleform_filter.rs`, `check_scaleform_temp_target_026g.py` | Patch 216: a Scaleform filter whose temporary render target Direct3D did not make is drawn without its filter (HAL::PushFilters) or, cached one pass from its target, not drawn that frame and its cache let go (drawCachedFilter), never pushed as a null target (revision 73's crash at 0x2B3777): two lohooks at CreateTempRenderTarget's returns; its check runs PushFilters, PopFilters, PushRenderTarget, PopRenderTarget and drawCachedFilter on a made-up HAL, the original and two broken builds beside (needs Unicorn; `tools/check scaleform-temp-target`) |
| `rust/patches/src/scaleform_capture.rs`, `src/scaleform_capture.toml`, `src/vostok/drawable_image.rs`, `check_scaleform_capture_026g.py` | Patch 93: the render thread's walk of a Scaleform DrawableImageContext's command queues (OnNextCapture 0x572660) never reaches a queue being destroyed (the rev-40 crash at a match's end): two lohooks; its check runs OnNextCapture and the queue's destructor on made-up contexts, the original beside (needs Unicorn) |
| `rust/patches/src/use_scan.rs`, `src/use_scan/rule.rs`, `src/use_scan.toml`, `src/vostok/use_scan.rs`, `check_use_scan_026g.py` | Patch 23 and the use scan it lives in: `base_player::detect_usable_object` (0x2D84C0) whole in Rust, a lohook at its start leaving by its `ret 8` (section 23); the rule (`rule.rs`) is pure, the game's calls `vostok`'s; patch 85 asks it whether Use is the game's |
| `rust/patches/src/subtick_hits.rs`, `src/subtick_hits.toml`, `src/vostok/ray_test.rs`, `check_subtick_hits_026g.py` | Patch 103: a bullet meets a player where he stood at the ms it crossed him, not where the 50 ms step left him (`../docs/notes/subtick_bullet_hits.md`); one lohook first in `bullet.ray_traced`'s chain; its check runs the game's own ray test (ray_test, rayTest, rayTestSingle) in both exes on made-up bodies (needs Unicorn) |
| `rust/patches/src/input_check.rs`, `src/input_check.toml`, `src/vostok/input.rs`, `check_input_check_026g.py` | Patch 99: a world takes no player input whose rotation no client makes (a NaN, an infinity, 1024 radians or more), as 0.27d's change_input refuses one: a lohook at change_input<player_input>'s start (0x1FAB50); its check runs that start on made-up inputs, the original beside (needs Unicorn) |
| `rust/patches/src/camera_walls.rs`, `src/camera_walls.toml`, `src/vostok/camera.rs` (`Orbit`), `check_camera_walls_026g.py` | Patch 132: the orbit camera (the warmup's before the start) stays on the player's side of the level, in front of the first wall between the pivot and the eye, smoothly, its spawn 0.75 m out of the body (the orbit's yaw turned a little to a side if it must be), then the game's own movement, only pulled in front of walls: a lohook after update_camera's view update (0x1F3650); its check runs update_camera from its start, the original beside, ray_test a stand-in (needs Unicorn) |
| `check_mouse_buttons_026g.py` | Patch 102 (`MOUSE_BUTTONS` in `patch_026g.py`): a side mouse button (mouse4..mouse8) is no left click in the lobby, login, options and match menus; its check runs the five handlers in both exes (needs Unicorn) |
| `rust/patches/src/mouse_pitch.rs`, `src/mouse_pitch.toml`, `src/vostok/mouse.rs`, `check_mouse_pitch_026g.py` | Patch 112: the mouse look's pitch with 16:9's h/w at every window while "Lock vertical sensitivity" is ticked, 1:1 at the vertical slider's value when unticked (user.cfg's `srp_mouse_vertical_locked`, `srp_mouse_vertical`); a lohook at on_mouse_move's pitch step, the two variables, the Settings' calls and the death camera's entry; its check runs on_mouse_move in both exes at 4:3 to 32:9, off and on, and the Settings' calls (needs Unicorn) |
| `rust/patches/src/footsteps.rs`, `src/footsteps.toml`, `src/vostok/footstep.rs`, `check_footsteps_026g.py` | Patch 101: a footstep that only a re-simulation makes (another player's late input) is heard instead of dropped; one lohook in on_player_sound_event's time test; and a foot step in a logic state with no foot material (movement 0: on site, dead) is dropped at on_foot_step's read of it (0x2A6545), which read the word before the boots' table (a rev71 crash in step_manager::on_step); its check runs the handler in both exes (needs Unicorn) |
| `rust/patches/src/step_ground.rs`, `src/step_ground.toml`, `src/vostok/step.rs`, `check_step_ground_026g.py` | Patch 153: a step whose ground ray meets nothing (a walker-only floor: a wagon's top, a loading station, a wall top) finds what the body stands on, as 0.69d does (`../docs/notes/footsteps.md`, "Silent ground"), and a step in water wades (the pack `water-steps`' surfaces, "Wading"); one lohook after `on_step`'s ray (`step.ground`); `vostok::step::play` plays a step of a material at a point through `on_step` for another patch; `SKHID_STEP_LOG=on` logs every step; its check runs `on_step` in both exes (needs Unicorn) |
| `rust/patches/src/sync_log.rs`, `src/sync_log.toml`, `src/vostok/desync.rs`, `check_sync_log_026g.py` | Patch 210: the sync log (`../docs/notes/sync-log.md`), the owner's diagnostic, off unless the game's environment has `SKHID_SYNC_LOG=on`: a line in the run's patch log for each input applied off the 50 ms grid (`carry.input`, order -1), each animation and stamina tick an input makes off the grid or a step makes from an off-grid time (`sync.animations`, tick_animations' entry 0x2D8EE0) and each world the server sends (`sync.world_load`, game_world_core::deserialize's entry 0x2D2770, which also names the load a replay is after); in Freeze Tag, once a second while the rule shows an enemy of the viewer on the map, whether update_minimap_players tested him (`minimap.enemy_spotted`, order -1) and listed him (`sync.minimap_listed`, 0x23951B) and how far he is; at most 20 lines a second of game time; it only reads, its check runs the three sites beside the original (registers and memory the same, off and on) |
| `rust/patches/src/exact_world.rs`, `src/exact_world.toml`, `src/vostok/exact_world.rs`, `check_exact_world_026g.py` | Patch 211: the world of a tick, for the match server's desync capture (`../docs/notes/desync_capture.md`): every world `game_state_history_item::hash` serializes (`world_hash.serialized`, 0x3251DC) kept in a ring of the last 32 ticks (640 KiB of `patches.state`); an upload request (0xF6) of 1 and a tick (`upload_request.case`, the dispatcher's case 0xF6 0x27A4F4, before the snapshot upload's request hook) uploads the ring's world of that tick with the snapshot upload's chunks, anything else goes on to the snapshot upload as before; the game says so in its 0xD8 (0x86/0x87, `late_join_026g.asm` connect_capability); its check runs both sites beside the original |
| `rust/patches/src/world_replay.rs`, `src/world_replay.toml`, `src/vostok/world_load.rs` (`WorldLoad::feed`, `end_at_world`) | Patch 278: a resync's world carries its replay (`../crates/srp-validate/src/carried.rs`, `../docs/notes/match.md` section 30): patch 87 (order 2 at `world_load.unpacked` and `world_load.raw`) parses it with the world and hands it on, each carried 0xE9, 0xEA, 0xEB/0xEC and 0xF3 goes to its own handler before the load, and the packet's reader of a raw world ends at the world; a world older than the newest 0xE5 taken (`set_time.generation`) is skipped first (order 1); the game says so in its 0xD8 (0x8E/0x8F, `late_join_026g.asm` connect_capability). No check yet |
| `rust/patches/src/keyboard_layout.rs`, `src/keyboard_layout.toml`, `src/vostok/keyboard_layout.rs`, `check_keyboard_layout_026g.py` | Patch 107: chat and console text follow the keyboard layout the window was last told of (under Wine the engine's logic thread never got it; the console typed key names, `c` for every key of a Cyrillic layout under Wine's Wayland driver); eight lohooks, in message_processor's two layout messages and its request's focus check, after translate_text's GetKeyboardLayout(0), before its move of a keypad digit to the digit row (a keypad digit with NumLock on types its digit in every layout), in the console's show and hide, and at the console's typed character (the keyboard's translate_text, as the chat's); its check runs message_processor, translate_text, the console's show and hide and insert_char_action::execute in both exes (needs Unicorn) |
| `rust/patches/src/key_remap.rs`, `src/key_remap.toml`, `src/vostok/keyboard.rs` (`KeyEvents`, `KeyMoves`), `src/vostok/system.rs`, `check_key_remap_026g.py` | Patch 110: the keys a desktop moves (xkb `caps:swapescape`, `ctrl:nocaps`) are moved in the game under Wine's Wayland driver, whose DirectInput codes are the physical keys'; one lohook in keyboard::execute after GetDeviceData moves each event's function key to the one the told layout names it; its check runs execute whole in both exes (needs Unicorn) |
| `rust/patches/src/hud_cursor.rs`, `src/hud_cursor.toml`, `src/vostok/hud_input.rs` (`MenuChange`, `CursorMovie`), `check_hud_cursor_026g.py` | Patch 113: the hud's kits and cursor start over at each match (the last match's pick stayed on the kits' tab), and the main menu covers the hud's cursor (Esc over the kits left it drawn under the menu's); five lohooks, at initialize_match's start, show_cursor's show and hide and game_options' activate and deactivate; its check runs each from the game's code on a made-up game, the original beside (needs Unicorn) |
| `rust/patches/src/ban_time.rs`, `src/ban_time.toml`, `src/vostok/login.rs` (`BanStatusText`), `src/vostok/clock.rs` (`FileTime`), `../crates/ban-reason` | Patch 116: a banned account's sign-in shows srp's reason, when the ban ends and how long it has left, from what srp's login server sends after a ban's code; two lohooks, at the sign-in answer and at set_status's built text |
| `rust/patches/src/sign_in_cipher.rs`, `src/sign_in_cipher.toml`, `src/vostok/openssl.rs`, `../crates/sign-in-cipher`, `check_sign_in_cipher_026g.py` | Patch 139: the sign-in's password goes through srp's own cipher where the game's protocol had TLS; five lohooks, the user name's answer and OpenSSL's SSL_connect, SSL_read, SSL_write and SSL_get_error after their prologue; its check runs a sign-in through the patched exe against Python's `cryptography` (needs it and Unicorn) |
| `rust/patches/src/free_for_all.rs`, `src/free_for_all.toml`, `src/vostok/respawn.rs`, `src/vostok/ui.rs` (`MatchClock`, the hud state), `check_free_for_all_026g.py` | Patch 142: a free-for-all (mode 8), each player his own side: he respawns alone at one of all clear points of the map's team-2 group, the hud movie gets his kills, the most kills and the kill target (`root.set_ffa_progress`), and the match's start and end their messages; twelve lohooks (the KD death event, the respawn tick's batching and selection, the respawn rule's save, load and a place's entry (each place's last two spawn points), a point's protection read, the options' two reads, update_player_icons' start, initialize_match's start, the welcome's mark); its check runs them in the patched exe with the game's own code around, the original beside (needs Unicorn) |
| `rust/patches/src/mode_welcome.rs`, `src/mode_welcome.toml` | Patches 142, 171, 270 and 279: the start line of srp's modes, one hook at `game_world_ui.welcome` (0x23B36A, after patch 88's): each mode says whether the match is its own and what its line needs (`Welcome`: Free for all's kills, Artifact Hunt, Catch the Artifact's held time as m:ss, Arms Race), and the dictionary's `st_start_match_welcome_message_<mode>` is shown with its `%1$s` for 6 s, as the game's welcome; the game's own modes (2, 3, 4; Research's 5 by `research_026g.asm`) keep the exe's; its tests are the crate's, its sites `check_free_for_all_026g.py`'s, `check_artefact_hunt_026g.py`'s and `check_catch_battery_026g.py`'s |
| `rust/patches/src/battery_hit.rs`, `src/battery_hit.toml`, `src/vostok/battery.rs`, `check_battery_hit_026g.py` | Patch 143: a battery's carrier hits with it, two strikes in turn (the ram, the shove): five states appended to the battery's machine (each strike's swing and recovery: take states over the content's authored clips, 0.2 s and 0.35 s; the shove's own carry before them, so the carry the machine stands in is the strike that comes next) entered from a carry by the melee key, fsm::tick leaving a swing striking with the gun-stock hit's bullet (the impact; a battery put away never strikes); two lohooks (the cook's callback after initialize_logic, fsm::tick's taken transition), a runtime callback (carry -> swing's predicate), a runtime vtable copy (the swing's may-be-put-away) and four filtered lohooks where a bullet reads its deactivated gun's user or posture (the gun's player and its battery's posture instead); a lohook giving a strike's kill the kill feed's battery icon (200); and the battery cook's request buffer given room for 64 (three displacements of process_loading_victory_item_core 0x2FA050, BATTERY_COOK_REQUESTS in patch_026g.py: the stock room of 20 takes three states); its check runs them inside initialize_logic, fsm::tick, emit_bullet, bullet::tick, deactivate and a save and load (needs Unicorn) |
| `rust/patches/src/artefact_skills.rs`, `src/artefact_skills.toml`, `src/vostok/artefact_skills.rs`, `check_artefact_skills_026g.py`, `src/artefact_keeper.rs`, `src/artefact_keeper.toml`, `src/vostok/keeper.rs`, `check_artefact_keeper_026g.py`, `src/artefact_courier.rs`, `src/artefact_courier.toml`, `src/vostok/courier.rs`, `check_artefact_courier_026g.py` | Patch 109: the artefact tree's skills the exe computes (`../docs/notes/artefact-skills.md`), their ranks packed in kit modifier 40; Resistance (+0.05 armour a rank against the anomalous hit types, 0x32A083), Onyx II (the landing 0x2D8220), Larkspur II (the activation 0x313333), Spring II (patch 54's reload nodes, its entry), Resonance and Cascade (the aura at the getters 0x2D5AE6 / 0x2D5C18, the protectors 0x32A020, the regeneration 0x32A53F), Keeper of the Artifacts (a Keeper gets a dormant artefact of the match's kind from the map's hidden pool at the match's start, into its first empty container, once a match: register_artefacts 0x31B8E0, the player's tick 0x2DAAD3), Courier (a respawn into another kit takes the dead kit's artefacts into the new kit's empty containers: the respawn rule's spawn 0x316DDA / 0x316EAB); their checks run the game's code for each (needs Unicorn) |
| `rust/patches/src/forest_glow.rs`, `src/forest_glow.toml`, `src/vostok/effect.rs`, `check_forest_glow_026g.py` | Patch 111: Forest Protection's grey glow on the arms while it protects a player (inside a damage zone, a rank of modifier 41 in its kit), seen by everyone; and the leg quarters, each passive artefact copy counting for a player (own and Resonance's shared, at most 4 a kind) lighting a quarter of its legs in its kind's colour, shown only by a game whose local player's current kit has Artifact Sight (513, modifier 40 bit 12) or that has no local player (pack artefact-glow@13); a place's third-person presenter given back to its current kit's object (the stock game left it on another kit's after a respawn, so other games showed none of that player's effects); played from the player's simulation tick with its own calculator, which ends each when the game no longer shows it; its check runs the tick, the effects' query and callback, the clock and the cook in the built exe (needs Unicorn) |
| `rust/patches/src/controller_position.rs`, `src/controller_position.toml`, `src/vostok/controller.rs`, `check_controller_position_026g.py` | Patch 118: a character controller's step never leaves its position non-finite: at player_step's epilogue (0x7C7D7) a position with an infinity or a NaN goes back to m_last_pos, where the step began; one lohook; a simulation change (`../docs/notes/client_patch.md` section 3.71) |
| `rust/patches/src/unplayed_match.rs`, `src/unplayed_match.toml`, `src/vostok/match_close.rs`, `check_unplayed_match_026g.py` | Patch 120: a match its game never played (the time rule's state 0: the handshake, a level loading, a level loaded before its first world) closes too, kicked, timed out, cut off or given its farewell: five lohooks (connect_to_match's connect, the logoff, close_current_match's guard, on_project_loaded's abort test, on_match_ready's end); its check runs each from the game's code on a made-up network client, the original beside (needs Unicorn; `../docs/notes/client_patch.md` section 3.74) |
| `rust/patches/src/faces.rs`, `src/faces.toml`, `src/vostok/skin_cook.rs`, `check_faces_026g.py` | Patch 123: every player drawn with srp's face of the account (`../docs/notes/face-choice.md`): the faces srp gives: the account's and its squad's by name (0x87's and 0x88's byte), a match's or replay's by place (its options' entry 5) until its scene is left; the character cook's head made from `body_parts.heads[face]`, its mask or helmet variant by the kit's models, its hair, `f<face>_` in the skin's name; a worn helmet's or mask's `data_head_<face>` entry when its config has one; a late joiner's face from srp's block after its proposal's profile; eight lohooks; its check runs each site, the head beside the original's (needs Unicorn; `../docs/notes/client_patch.md` section 3.87) |
| `rust/patches/src/geometry_share.rs`, `src/geometry_share.toml`, `src/vostok/memory.rs`, `check_geometry_share_026g.py` | Patch 164: a pooled vertex or index buffer with the same bytes, stride and pool as a live one (8 KiB or more) takes that one's range of the render's geometry pool, not a copy: each character skin makes every part's mesh again (skeleton_combined_model_cook), so two skins with a part in common held it twice, and faces make more skins (`../docs/notes/client_patch.md` section 3.88). Three lohooks: hw_buffer_pool::allocate's start (bytes a kept range holds: that range, `ret 14h` with 1), untyped_buffer's pooled path (its new range kept, SipHash-2-4 twice over its bytes), hw_buffer_pool::deallocate's start (a range another buffer holds stays); a table of 2048 ranges under a lock. The memory profile tells the pools and the sharing (`pool` lines). Drawn the same; nothing a match computes; `check_geometry_share_026g.py` runs the three sites over a made-up pool in both exes (Unicorn) |
| `rust/patches/src/weapon_stats.rs`, `src/weapon_stats.toml`, `src/vostok/weapon_stats.rs`, `check_weapon_stats_026g.py` | Patch 165: what each place did with each weapon in a match (kills, of them headshots, through cover and by a ricochet, deaths, shots, hits, damage, kill distances, time held), counted beside the statistics and saved after their tail in the world (`docs/notes/kill_weapon.md` section 4). Its table's type, wire layout and domains are `crates/srp-validate/src/world/weapons.rs`, the same code the match server reads it with. See "Per-weapon counts (patch 165)". |
| `check_kick_lobby_026g.py` | Patch 119 (`KICK_TO_LOBBY` in `patch_026g.py`): a game the match server kicks (0xFD) goes back to the lobby as one whose link was lost does: close_current_match's jump table sends reason 4 to reason 1's `31` and world end; its check runs on_match_disconnected in both exes for every reason and state (needs Unicorn; `../docs/notes/client_patch.md` section 3.72) |
| `rust/patches/src/memory_report.rs`, `src/memory_report.toml`, `src/vostok/memory.rs` | Patch 126: the game tells the match server how much memory it has left: each registered arena's size, use and largest free block, the address space and the video budget, when a match connection's first world is in and when the match closes on it; to `srp_patches.log` too, and in the generic client-report carrier (`srp_validate::report`); two lohooks on sites patch 97 has (`../docs/notes/memory-report.md`, `../docs/notes/client_patch.md` section 3.76) |
| `check_memory_defaults_026g.py` | Patch 37 (`MEMORY_DEFAULTS`), patch 124 (`ARENA_DEFAULTS`), patch 128 (`THREAD_STACKS`) and patch 129 (`MT_ARENA` in `patch_026g.py`): the resource floor (768 MiB), the resources helper (32 MiB) and render (320 MiB) arenas' defaults, a command-line value still taking over, an engine thread's stack (2 MiB), the multithreaded arena's floor (1024 MiB, with or without its key) and allocate_arenas' stack term; its check runs the native option reads, the registrations' sizes, threading::spawn to CreateThread and the stack term's sum in both exes (needs Unicorn; `../docs/notes/client_patch.md` sections 3.75, 3.77 and 3.78) |
| `rust/patches/src/animation_math.rs`, `src/animation_math.toml`, `src/vostok/trig.rs`, `animation_math_026g.asm`, `check_animation_math_026g.py` | Patch 136: the animation's sines, cosines and atan2 (nine calls of the x87's fsin, fcos, fpatan whose results are stored as floats at once) computed with SSE2 doubles where the float is provably the x87's, the game's own function otherwise; time_channel::domain's knot search without a `div` per try, four knots a try. The same floats; the check runs the game's functions in both exes (needs Unicorn), the crate's ignored test every float against the CPU's x87 (`../docs/notes/client_patch.md` section 3.80) |
| `rust/patches/src/animation_math.rs`, `src/animation_math.toml`, `src/vostok/trig.rs`, `animation_math_026g.asm`, `check_animation_math_026g.py` | Patch 136: the animation's sines, cosines and atan2 (nine calls of the x87's fsin, fcos, fpatan whose results are stored as floats at once) computed with SSE2 doubles where the float is provably the x87's, the game's own function otherwise; time_channel::domain's knot search without a `div` per try. The same floats; the check runs the game's functions in both exes (needs Unicorn), the crate's ignored test every float against the CPU's x87 (`../docs/notes/client_patch.md` section 3.80) |
| `rust/patches/src/locator_names.toml`, `locator_names_026g.asm`, `check_locator_names_026g.py` | Patch 226: fixed_string<32>::createf (0x20B410), the sixteen names hand_to_weapon_ik_solver::set_weapon_locators makes at each weapon activation of a world's restore, written directly for a "%s" and text of at most 31 bytes, the original (vsnprintf) for anything else: the same strings; its check runs createf on the game's names and 3000 made-up formats, and set_weapon_locators whole, in both exes (needs Unicorn) |
| `rust/patches/src/mesh_ray_bounds.toml`, `mesh_ray_bounds_026g.asm`, `check_mesh_ray_bounds_026g.py` | Patch 262 expands a quantized triangle mesh node's bounds in SSE2 before Bullet's scalar ray slab test. |
| `rust/patches/src/bullet_motion.toml`, `bullet_motion_026g.asm`, `check_bullet_motion_026g.py` | Patch 263 evaluates the X, Y and Z components of moving projectile segments together, preserving their scalar operation order and the engine's near-vertical branch. |
| `rust/patches/src/compound_ray_stack.toml`, `compound_ray_stack_026g.asm`, `check_compound_ray_stack_026g.py` | Patch 264 starts each compound-child ray traversal with 128 pending-node pointers in its frame. |
| `rust/patches/src/scaleform_thread_command.toml`, `scaleform_thread_command_026g.asm`, `check_scaleform_thread_command_026g.py` | Patch 265 holds a reference to each queued Scaleform thread command until its callback is destroyed. |
| `rust/patches/src/compound_sweep_stack.toml`, `compound_sweep_stack_026g.asm`, `check_compound_sweep_stack_026g.py` | Patch 268 gives compound convex sweeps 64 frame-local pending-node slots and retains heap growth. |
| `rust/patches/src/sprint_recoil.rs`, `src/sprint_recoil.toml`, `src/vostok/weapon_animations.rs` | Patch 273: the recoil animations (recoil_horiz, recoil_vert, camerashake_v2) stay on in the stand state's sprint and jump. weapon_core::selected_animations (0x2E10B0) left them out there, and with no weight interpolator the mixer dropped and re-added them whole in one tick, so the eye (bone Item, player+44Ch) jumped 0.44 degrees in pitch and 0.11 in yaw in one frame at every sprint press and release. A lohook at its stand-state test (`weapon_animations.recoil_test`, 0x2E113F) takes the recoil path (0x2E114D) for movement ids 3 and 4. Neither state can fire (fire_pred 0x2E3CB0). Simulation change. |
| `rust/patches/src/recoil.rs`, `src/recoil.toml`, `src/vostok/recoil.rs`, `../crates/recoil`, `check_recoil_026g.py` | Patch 274: the recoil calculator's shot (0x331C50) and tick (0x331A50) are the `recoil` crate's rule, their whole bodies (lohooks at their starts, out by their own `ret` and `ret 4`). A kick arrives whole whatever the rate of fire (the game lost up to a tick of each), and the controller's way back starts once the weapon could have fired again and `compensation_delay` more, not between the shots of a held trigger. A weapon's `recoil` config may say `compensation_delay`, `kick_time`, `recoil_limit`, `first_shot_recoil_scale`, `first_shot_reset_time`, `aimed_recoil_scale` and `crouch_recoil_scale`: read at weapon_core's constructor after the game's recoil loader (`recoil.loaded`, 0x2DF2AF), kept by the weapon until its destructor (`sights.destroyed`, after patch 206's). The world's recoil state is unchanged. The match server's bots run the same crate. Its check runs every tick and shot of made-up weapons in the patched exe against the rule (needs Unicorn; `../docs/notes/recoil.md`). Simulation change. |
| `rust/patches/src/dbvt_ray.toml`, `dbvt_ray_026g.asm`, `check_dbvt_ray_026g.py` | Patch 225: btDbvt::rayTestInternal (0xB5CA0), the broadphase walk of every ray test and convex sweep, with its stack on the stack (no btAlignedAlloc, zeroing and free a call) and the boxes in registers: the same leaves to the callback in the same order; its check runs btDbvtBroadphase::rayTest whole in both exes on 3000 made-up trees and rays and 340 deep trees, the patch made to recurse (needs Unicorn) |
| `rust/patches/src/v021d_render.rs`, `src/v021d_render.toml`, `src/vostok/render_stage.rs`, `src/vostok/effect_compile.rs`, `check_rain_v021d_026g.py` | Patch 130: the ported 0.21 maps render the 0.21 way: effect_wet_surface and effect_rain compile 0.21 twins of their techniques after their own (the wet pass with `wet_surface_v021d.ps`, the drops with `ported/v021d/engine/rain_drop`), and on the scene of a project whose config says `srp_renderer_v021d` the wet pass runs at any shading quality with its twin, the drops with theirs and 0.21d's half-float rain_drops_parameters1.zw; a material with `srp_grass_v021d` takes the 0.21 grass vertex shaders, one with `srp_water_v021d` the 0.21 wave normals; the sky stage's god-rays pass is skipped on that scene; fourteen lohooks; its check runs both compiles whole, the map's sites, the god-rays pass's entry, compile_begin and the water's compile in both exes, 0.21d's drop parameters in its own (needs Unicorn; `../docs/notes/client_patch.md` section 3.82) |
| `rust/patches/src/material_shaders.rs`, `src/material_shaders.toml`, `src/vostok/names.rs`, `src/vostok/effect_compile.rs`, `check_material_shaders_026g.py` | Patch 221: a material draws with the shaders, textures and constants its own config names: `srp_pixel_shader = { from, to }` swaps the PS family at compile_begin's begin_pass (every material effect), `srp_constants` (float4s by name) are sent at compile_begin's end, `srp_textures` (`{ slot, texture_path }`) bound at an effect class's texture site (the forward water's t_normal_map, in a chain with patch 130's); names a config gives are kept in an arena pool; a material without the keys compiles as before. Ported 0.69d water draws with resource-porter's `forward_water_069d.ps` (pack `water-069d`). Three lohooks; its check runs compile_begin whole and the water's compile to its t_normal_map in both exes (needs Unicorn; `../docs/notes/client_patch.md` section 3.116) |
| `rust/patches/src/memory_profile.rs`, `src/memory_profile.toml`, `src/vostok/memory_profile.rs`, `memory_profile_026g.asm`, `check_memory_profile_026g.py`, `../scripts/memory-profile/analyze.py` | Patch 127: a memory profiler of the engine's arenas for the owner and for workers' local tests, never players: on with `SKHID_MEMORY_PROFILE=on` in the game's environment. Off, the exe keeps the game's allocator bytes: its five gates (dlmalloc's three entries, ptmalloc3's two frees of mapped blocks) and the out-of-memory hook are installed on demand (`install = "on_demand"`, written at the start only when on). On, each block is counted to its arena and the call site that asked; snapshots (each arena's use, holes and sites; the address space) go to `srp_memory_profile.txt` in the user data folder at a world in, a match closing, a full arena and Scroll Lock; `analyze.py` prints the report; its check runs dlmalloc on a made-up arena in both exes and reads the snapshot (needs Unicorn; `../docs/notes/memory-profile.md`) |
| `rust/patches/src/texture_pool.rs`, `src/texture_pool.toml`, `src/vostok/texture_pool.rs` | Patch 182: a streamed texture that wants a size whose pool slots are all taken gets a new slot of that size, as a load does (add_texture 0x3D3010), when the engine made its table at full size, the pool has room, the slots made stay within 256 MiB for the game and the device makes such a texture right then (add_texture has no soft failure), and otherwise takes the largest smaller size with a free slot, instead of keeping its small load-time mips until a slot of exactly that size frees (the pools are a fixed table of slots per size: 60 of 2048x2048 BC1, 30 of BC3, 120 of 1024x1024, ...; few for some sizes: 30 of 2048x2048 BC3, which Cologne fills with its own, 10 of 512x256 BC1, which the players' boots, helmets and torsos fill; the camouflage a game bakes holds big slots at full size outside the streaming); a lohook at process_streaming's no-slot path (0x15433E); `SKHID_TEXTURE_STREAMING_LOG=on` logs each such request (`../docs/notes/client_patch.md` section 3.99) |
| `rust/patches/src/texture_streaming.rs`, `src/texture_streaming.toml`, `src/vostok/streaming.rs`, `check_texture_streaming_026g.py` | Patch 137: texture streaming's per-frame bookkeeping in Rust, the same values: scene::update_streaming_data (every streaming record from its proxy, the three proxy classes' virtuals read once by their vtable, one square root a surface) and resource_manager::get_texture_video_memory_size (the registry's texture memory without the "$user$" names, searched 16 bytes at a time); two lohooks, each the whole function, the update only on a frame that launches the streaming worker and the sum only while the render statistics are drawn; its check runs both functions on made-up scenes and registries in both exes, every byte the same, and counts their instructions (needs Unicorn; `../docs/notes/client_patch.md` section 3.79) |
| `rust/patches/src/texture_streaming.rs`, `src/texture_streaming.toml`, `src/vostok/streaming.rs`, `check_texture_streaming_026g.py` | Patch 137: texture streaming's per-frame bookkeeping in Rust, the same values: scene::update_streaming_data (every streaming record from its proxy, the three proxy classes' virtuals read once by their vtable, one square root a surface) and resource_manager::get_texture_video_memory_size (the registry's texture memory without the "$user$" names, searched 16 bytes at a time); two lohooks, each the whole function, the update only on a frame that launches the streaming worker and the sum only while the render statistics are drawn, and a third over process_pending_remove_texture_instances' walk (by the record's copy of its owner), the records asked of memory a few ahead of their update, and a fourth that passes renderer::render's two sums over the texture pools while the render statistics are not drawn; its check runs both functions on made-up scenes and registries in both exes, every byte the same, and counts their instructions (needs Unicorn; `../docs/notes/client_patch.md` section 3.79) |
| `rust/patches/src/texture_pool.rs`, `src/texture_pool.toml`, `src/vostok/texture_pool.rs` | Patch 182: a streamed texture that wants a size whose pool slots are all taken takes the largest smaller size with a free slot, instead of keeping its small load-time mips until a slot of exactly that size frees (the pools are a fixed table of slots per size: 60 of 2048x2048 BC1, 30 of BC3, 120 of 1024x1024, ...); a lohook at process_streaming's no-slot path (0x15433E); `SKHID_TEXTURE_STREAMING_LOG=on` logs each such request (`../docs/notes/client_patch.md` section 3.99) |
| `rust/patches/src/light_occlusion.rs`, `src/light_occlusion.toml`, `src/vostok/occlusion.rs` | Patch 190: the hi-Z occlusion no longer drops the light of a place for a frame (`../docs/notes/renderer-026g.md` 5.7): three lohooks at the stores of the hi-Z answers in stage_visibility::occlusion_culling (`hiz.probe_answer` 0x1B81E3, `hiz.ambient_light_answer` 0x1B8043, `hiz.light_answer` 0x1B7C2B): an environment probe or ambient light is always stored visible, a point or spot light occluded only after four occluded answers in a row; rendering only |
| `rust/patches/src/first_person_occlusion.rs`, `src/first_person_occlusion.toml`, `src/vostok/occlusion.rs`, `check_first_person_occlusion_026g.py` | Patch 213: the hi-Z occlusion never leaves a first-person surface out (`../docs/notes/renderer-026g.md` 5.7; the red dot that flickered when scoping or moving): a lohook at the store of a model surface's answer in stage_visibility::get_results_and_prepare_bounds_models (`hiz.model_answer` 0x1B7AB7) stores it visible when the surface is drawn in the first-person pass (its model's foreground byte +114h or its own +63h), a world surface's as the game answered; rendering only; its check runs the function whole in both exes (Unicorn) |
| `rust/patches/src/sun_shadow_cut.rs`, `src/sun_shadow_cut.toml`, `src/vostok/sun_cascades.rs`, `check_sun_shadow_cut_026g.py` | Patch 222: after a camera cut (the eye over 2 m from the frame before's: a respawn, the death camera, a spectator's switch) the sun's cached cascades are drawn again whole (`../docs/notes/renderer-026g.md` 4.5; School (v0.69)'s terrain_06 sunlit after a jump from the gym): a lohook after stage_shadow_direct::execute placed the cascades (`shadow_direct.cascades_placed` 0x172FBF) sets the stage's own cache reset for that frame (+2Ch 1, its count +2Dh 101); rendering only; its check runs the step frame after frame in both exes (Unicorn; `tools/check sun-shadow-cut`) |
| `rust/patches/src/scaleform_staging.rs`, `src/scaleform_staging.toml`, `src/vostok/scaleform_staging.rs` | Patch 253: a Flash texture's staging copy is let go once MappedTexture::Unmap (0x2BD720) has copied it into the texture (`scaleform.texture_unmapped` 0x2BD82B); MappedTexture::Map makes it again the next time (its slot 0), as it does the first time. The copies held system memory for every image the Flash UI uploads |
| `rust/patches/src/effect_ready.rs`, `src/effect_ready.toml`, `src/vostok/material_effects.rs` | Patch 233: material_effects_instance_cook::on_effect_ready (0x1363C0) gives back the second array query_effects made for it (the variant masks, 0x136175), which it never freed: a lohook at its exit's join (`material_effects.effect_ready_end` 0x136F7C) frees it to the render's allocator as the game frees the first; about 30 000 blocks a match no longer kept in the render arena |
| `rust/patches/src/shadow_cache_kept.rs`, `src/shadow_cache_kept.toml`, `src/vostok/shadow_cache.rs` | Patch 230: a sun cascade that did not move keeps its cache (`../docs/notes/renderer-026g.md` 4.5): with a scroll of 0 (`shadow_direct.scroll` 0x173640) its map is the cache's CopyResource instead of the copy_shadow_map draw, and without a static caster drawn into it that frame (`shadow_direct.static_draw` 0x173892) its cache is neither cleared (`shadow_direct.cache_clear` 0x173719) nor copied back (`shadow_direct.cache_copy` 0x1739FD); only with the CopyResource copy-back (feature level 10_1, r_csm_depth_stencil_copy); rendering only |
| `rust/patches/src/sun_shadow_blend.rs`, `src/sun_shadow_blend.toml`, `src/vostok/sun_shadow_mask.rs` | Patch 341: a sun cascade's shadow pass (`stage_shadow_mask::execute` 0x1A1910) is also given the next cascade's map, matrix and bias (`t_cascaded_shadow_map_next`, `view_to_shadow_next`, `z_bias_next`; hosts registered at `shadow_mask.constructed` 0x1A14FC, set at `shadow_mask.cascade_constants` 0x1A2008), for the pack `sun-shadow`'s programs, which draw a cascade's rim from both (`../docs/notes/renderer-026g.md` 4.6); the game's own programs name none of them; rendering only |
| `rust/patches/src/god_rays_once.rs`, `src/god_rays_once.toml`, `src/vostok/render_stage.rs` | Patch 223: the god rays are worked out once a frame (`../docs/notes/renderer-026g.md` 8, "The god rays"): a lohook in the god-rays pass past its gates (`atmosphere.god_rays_mask` 0x1A5562) sends the geometry stage (stage_atmosphere +ACh 1) to the apply (0x1A56EC) when the sky stage drew the mask and the rays for the same scene view that frame; both applies stay, so the picture is the same; rendering only |
| `rust/patches/src/forward_sky_copy.rs`, `src/forward_sky_copy.toml`, `src/vostok/render_stage.rs` | Patch 224: the sky's forward stage (slot 13) copies generic0 into generic1 only when it lists a model to draw (`../docs/notes/renderer-026g.md` 9.2): a lohook before stage_forward::execute's copy (`forward.copy` 0x1ABA55) goes past it (0x1ABADE, ESI 0) for the sky's stage (+94h 1) with no model; nothing reads generic1 before the next copy into it, so the picture is the same; rendering only |
| `rust/patches/src/simd_dispatch.rs`, `src/simd_dispatch.toml`, `src/vostok/cpu.rs`, `hooks_026g.py` (`variants`), `check_simd_variants_026g.py`, `check_simd_variants_026g.rs` | Patch 293: the processor's instruction sets read once at the start (`memory.arenas_ready`, order 0: CPUID, XGETBV for the OS's YMM state); a code hook's `variants` (SSE4.1, AVX2) installed there by pointing the build's jump at the best one the processor runs, nothing checked per call; `SKHID_SIMD=sse2` keeps every baseline; the CRC's carry-less fold takes the same read; the check runs every variant against its baseline natively |
| `rust/patches/src/taa_input_direct.rs`, `src/taa_input_direct.toml`, `src/vostok/render_stage.rs` | Patch 291: with temporal anti-aliasing the copy_rewrite pass draws straight into the TAA's input, $user$albedo (`../docs/notes/renderer-026g.md` 10.1): lohooks at the pass's target (`postprocess.rewrite_target` 0x1B2E3E, ECX 0Dh for get_rt instead of 34h) and before the copy of $user$present into $user$albedo (`postprocess.taa_input_copy` 0x1B2E6C, past it to the TAA's apply 0x1B2EC2), in a frame whose last pass (the aberration and its copy back into $user$present) runs; rendering only |
| `rust/patches/src/taa_accumulate.rs`, `src/taa_accumulate.toml`, `src/vostok/render_stage.rs` | Patch 347: the temporal anti-aliasing accumulates (`../docs/notes/renderer-026g.md` 10.1, "Accumulating resolve"): the history copied from the resolve's picture (`postprocess.history_source` 0x1B2F4A, ECX 34h for get_t instead of 0Dh), the projection's jitter through eight Halton (2, 3) places, one a frame (`taa.jitter_offsets` 0x1BE560, both of push_jittering's pairs written), the place handed to the resolve as `frame_index` (`postprocess.taa_frame_index` 0x1B2F19); with the resolve `temporal-aa@5`; rendering only |
| `rust/patches/src/particle_turbulence.rs`, `src/particle_turbulence.toml`, `src/vostok/particle.rs`, `src/vostok/trig.rs`, `check_particle_turbulence_026g.py` | Patch 297: particle_action_turbulence::update 0x36B5D0 in Rust, the game's floats ("The particles' turbulence in Rust" below): a copy of the action's vtable (`particle.turbulence_update`, slot 4) that each turbulence takes as it is made (`particle.turbulence_made_config` 0x365776, `particle.turbulence_made_binary` 0x3728D8); the noise, its floor and the fractal sums as SSE floats in the game's order, the sine times its ratio from vostok::trig (`sin_times`) and the normalize's x87 inverse root as SSE floats (the render thread's x87 runs at precision 24); the game's own update for a real domain, a refused sine, other float modes or noise not made yet; rendering only; its check runs the update in both exes (Unicorn; `tools/check particle-turbulence`) |
| `particle_bounds_026g.asm`, `rust/patches/src/particle_bounds.toml`, `check_particle_bounds_026g.py` | Patch 298: particle_emitter_instance::tick's growth of the instance's box by each live particle (`particle.tick_bounds` 0x36015A..0x3606C5: the render position and it plus and minus half the size's x, twice) as minps / maxps in SSE lanes instead of 30 compares and branches and ten unforwardable stack reads ("The particle emitter's box in SSE lanes" below); the same floats; rendering only; its check runs the block in both exes (Unicorn; `tools/check particle-bounds`) |
| `rust/patches/src/movement_bonuses.rs`, `src/movement_bonuses.toml`, `src/vostok/movement.rs`, `check_movement_bonuses_026g.py` | Patch 228: the armour rolls of movement (`../docs/notes/built-in-bonuses.md`, "Rolled kinds of srp's"): two lohooks in base_player::movement_speed 0x2DBB50, `movement.ratios` (0x2DBB93) scales a crouch state's desired and minimal speed ratios by 1 + the kit's srp crouch-walk speed and a backward state's by 1 + its srp backpedal speed (patch 229: the trousers' rolls), `movement.aimed` (0x2DBC42) keeps the aimed speed with modifier 20 (the boots' roll, Battle stance) where the native took the lower without it; every player of every game; its check runs the function in both exes (Unicorn; `tools/check movement-bonuses`) |
| `rust/patches/src/movement_bonuses.rs`, `src/movement_bonuses.toml`, `src/vostok/movement.rs`, `check_movement_bonuses_026g.py` | Patch 228: the armour rolls of movement (`../docs/notes/built-in-bonuses.md`, "Rolled kinds of srp's"): two lohooks in base_player::movement_speed 0x2DBB50, `movement.ratios` (0x2DBB93) scales a crouch state's desired and minimal speed ratios by 1 + the fraction of the kit's modifier 37 (`use_artefact`, unread by 0.26g; its whole units the Artifact-master's mark, `kit_marks.rs`: the trousers' crouch-walk speed), `movement.aimed` (0x2DBC42) keeps the aimed speed with modifier 20 (the boots' roll, Battle stance) where the native took the lower without it; every player of every game; its check runs the function in both exes (Unicorn; `tools/check movement-bonuses`) |
| `rust/patches/src/ao_contact.rs`, `src/ao_contact.toml`, `src/vostok/ssao.rs`, `check_ao_contact_026g.py`, `../shaders/sm_4_0/ssao_contact.ps`, `../shaders/ao.sh` | Patch 240: the ambient occlusion draws 0.69d's contact occlusion (`../shaders/sm_4_0/ssao_contact.ps`, pack `ao-contact`) instead of 0.26g's screen-space programs and their 8-pixel grid (`../docs/notes/renderer-026g.md` 5.6): three lohooks in effect_ssao_accumulation::compile 0x1CE5D0 (`ssao_accumulation.begin_pass0/1`, `.compiled`) compile its two techniques once more with `ssao_contact` and `ssao_contact_hq` (techniques 2 and 3, patch 203's way), `ssao.technique` (0x17DA44) applies 2 or 3 on a map whose ao_radius is 0 or more, `ssao.parameters` (0x17DA8B) sends the radius's magnitude (below 0: the map keeps 0.26g's programs, the per-map switch), `ssao.decode_position` (0x17D92B) leaves out the stage's first pass (the half-resolution position, render target 1) without SSDO, whose program alone reads it; rendering only; its check runs the three pass steps in both exes (Unicorn; `tools/check ao-contact`) |
| `rust/patches/src/frame_limit.rs`, `src/frame_limit.toml`, `src/vostok/clock.rs` | Patch 255: the Graphics tab's frame rate limit with DirectX 11 (`../docs/notes/dxvk-option.md`, "Frame rate limit"): without DXVK, right before each Present of the game's swap chain (`render_output.present`, last of its chain), a wait until the frame is due on the limit's schedule (one period after the last frame's due moment: no drift; a late frame goes at once, one a period late starts the schedule again), by a high-resolution waitable timer (or Sleep at 1 ms) and a spin on QueryPerformanceCounter for the last 1-2 ms; the limit is patch 83's saved `srp_dxvk_frame_limit`, at once; with DXVK nothing (DXVK's own limiter); the render's Present only, no simulation change |
| `rust/patches/src/tank_autostart.rs`, `src/tank_autostart.toml`, `check_tank_autostart_026g.py` | Patch 252: the oxygen tank on at respawn (`../docs/notes/tank-autostart.md`): with Settings, Gameplay, "Start oxygen tank on respawn" ticked (`srp_tank_autostart`, patch 83's settings), the player's own game presses the quick key of the oxygen tank's quick slot for him at the first input of each life (`input_builder.end`, before patches 206, 149 and 78) while the tank is off with air, held until his game shows it on; once a life (its spawn time), never on a rollback or a loaded world; only the input a key makes, no simulation change; its check runs the builder in both exes (needs Unicorn; `tools/check tank-autostart`) |
| `rust/patches/src/srp_modifiers.rs`, `src/srp_modifiers.toml`, `src/vostok/srp_modifiers.rs`, `check_srp_modifiers_026g.py` | Patch 229: srp's own player modifiers beside the game's 68 (`../docs/notes/srp-modifiers.md`): eleven lohooks keep one table (a twelfth, at `medical.hit`, cuts a blast's damage by body armour's blast protection), an armour piece's or a booster's srp modifiers read from its cooked config at its constructor's entry (0x33EAA0, 0x33F690) and dropped at its destructor's (0x33EFE0, 0x33F850), counted for the kit armor/booster::add_modifiers links it into (0x33F3B4, 0x33F9A4) until the game empties that kit's lists (initialize 0x2DACD7, deserialize 0x2DB753, reset_kit 0x2DBEEE, the kit record's constructor 0x2F7BE1, copy_kit 0x284EF4); `vostok::srp_modifiers::of` the one getter (patches 228, 109, 76); its check runs a kit's life in both exes (Unicorn; `tools/check srp-modifiers`) |
| `rust/patches/src/model_culling.rs`, `src/model_culling.toml`, `src/vostok/models_tree.rs`, `check_model_culling_026g.py` | Patch 234: render::scene's model tree (+9B7664h) answers its frusta from a mirror of its objects' boxes, four objects to a block of flat arrays and 32 to a group's box, tested four at a time in SSE; a copy of loose_oct_tree's vtable on the tree from its birth (insert, erase, move keep the mirror; the two object queries, unmove_all and the destructor are the mirror's). The same objects found (each by the game's own box test, lane for lane), in the mirror's order; rendering only. The check runs the scene's add, update, remove, select_models, unmove_all and destructor in both exes (needs Unicorn) |
| `rust/patches/src/grass_culling.rs`, `src/grass_culling.toml`, `src/vostok/grass_tree.rs`, `detail_026g.c`, `check_grass_culling_026g.py` | Patch 307: grass_world's patches tree (+1C0h) walked only as far as its caller keeps patches: process_culling's camera query to the culling distance (100 m, the detail setting's; Maximum walks it all), the shadow pass's cascade queries to their draw distance (25 m), each with 2 m more. The walk is cuboid_object::query's (the same tests in the same order) with nodes and objects beyond that left out; a copy of loose_oct_tree's vtable on the tree from its birth, armed by the site before each query. What the callers keep is the same, in the same order (the shadow pass's query is the game's when two of its patches share a sort key); rendering only. The check runs process_culling and the shadow pass whole in the build with and without the patch's methods and in the original exe (needs Unicorn) |
| `rust/patches/src/draw_no_tree.rs`, `src/draw_no_tree.toml`, `src/vostok/draw.rs` (`DeadTick`), `check_draw_no_tree_026g.py` | Patch 261: mt_draw does not tick a not alive player's animation player when it has no tree (a place's player never spawned: the crash of 2026-11-22 at 0x3A19F9; `../docs/notes/client_patch.md` 3.104): one lohook at the tick's time read (`player_draw.dead_tick`, 0x24752B) exits to the tick's join; one line a player in srp_patches.log; the draw alone; its check runs mt_draw's tick in both exes on made-up players (needs Unicorn) |
| `rust/patches/src/zone_guards.rs`, `src/zone_guards.toml`, `src/vostok/zone_guard.rs` | Patch 192: a damage zone and the players it holds out of step no longer move memory (`../docs/notes/client_patch.md` 3.102): two lohooks at the stock game's two unchecked finds, `zones.unsubscribe_find` 0x2DBEAA (base_player::unsubscribe_from_actions: a subscriber not there memmoved -4 bytes) and `zones.left_find` 0x319811 (damage_zone_core::on_objects_left: an object not in the inside list popped its last entry); each skips the erase of what is not there and logs a line; `check_zone_guards_026g.py` |
| `rust/patches/src/use_prompt.rs`, `src/use_prompt.toml`, `src/vostok/use_prompt.rs`, `check_use_prompt_026g.py` | Patch 195: a use's progress bar ends with the use (`../docs/notes/client_patch.md` 3.101): one lohook at set_using_progress_message's start (`use_prompt.progress`, 0x23A430) writes 0 to the ui's last prompt key (+334h), so set_using_info_message gives the next prompt again; the hud alone; its check runs both functions in both exes on a made-up hud (needs Unicorn) |
| `rust/patches/src/profile_kit.rs`, `src/profile_kit.toml`, `src/vostok/profile_kit.rs`, `check_profile_kit_026g.py` | Patch 199: the lobby is given the kit it shows whole, in one call (`../docs/notes/client_patch.md` 3.104): lobby_menu::on_profile_changed's root.fill_player_profile_items (`lobby_menu.profile_items`, 0x222A07) is not made, and at its root.update_profile_slots_count (`lobby_menu.profile_counts`, 0x222CA1) the items value gets `item_slots` and `artifact_slots` and is given in its place; the lobby alone; its check runs both sites in both exes (needs Unicorn) |
| `rust/patches/src/player_kit.rs`, `src/player_kit.toml`, `src/vostok/player_kit.rs`, `check_player_kit_026g.py` | Patch 308: another player's kit in the information window carries its pockets' size and pocket skills (`../docs/notes/client_patch.md` 3.132): lobby_menu::fill_victory_screen_player after each kit's artifact_slots (`lobby_menu.player_kit`, 0x29E685) gives the kit's object `pocket_size` (apply_kit_parameter of modifier 11h of that kit, as the own kit's root.set_quick_slot_size) and `additional_medicine`, `heavy_grenades`, `heavy_traps` from its modifiers 43 and 47; the lobby alone; its check runs the site in both exes (needs Unicorn) |
| `rust/patches/src/weapon_hide.rs`, `src/weapon_hide.toml`, `src/vostok/weapon_hide.rs`, `check_weapon_hide_026g.py` | Patch 309: a weapon hidden while aimed leaves nothing in the scene (`../docs/notes/client_patch.md` 3.133, `../docs/notes/weapon-show.md`): at weapon::on_hide's entry (`carry.weapon_hide`, 0x243FA0, after patch 78) a weapon whose aimed state is in the scene (+181Dh) and that on_hide would hide wrong (a red dot in first person: the body left; any optic out of first person: the aimed sight left) is put back to idle by the game's own remove_aimed_rifle_scope_from_scene (0x244C50), so on_hide hides an idle weapon; a line in `srp_patches.log`; weapon_cook::delete_resource (`attachments.release`) says a weapon freed with a model still in the scene; its check runs on_hide whole in both exes (needs Unicorn) |
| `rust/patches/src/match_objects.rs`, `src/match_objects.toml`, `src/vostok/match_objects.rs`, `check_match_objects_026g.py` | Patch 311: what a match's rules put in its project leaves it with the match (`../docs/notes/client_patch.md` 3.135): at pvp_match_core's project step's entry (`match_core.insert`, 0x2D5860) the project's count of server objects (+1Ch) is kept with the match, and at that match's unload's entry (`match_core.unload`, 0x2D57F0) the server objects are cut back to it: the respawn rule's points (0x317040) and the gather and vi_spawn rules' victory-items containers (0x313EA0), appended at every match and emptied by nothing; a project still referenced when a game comes back to its match (the server's let-go of a game that did not install a late joiner) kept the dead objects, and on_inserted (0x2F8720) crashed on a point's null zones (0x2F4768) or would call a freed container (0x2F8756); its check runs the project step, the unload's entry and on_inserted in both exes (needs Unicorn) |
| `rust/patches/src/start_at_once.rs`, `src/start_at_once.toml` | Patch 310: a match made for one place plays from its first entry (`../docs/notes/client_patch.md` 3.134): the options reads (`static_info.options_read`, `replay.options_read`) take srp's entry 12 of the block after the options, and a lohook at timelimit_rule_core's constructor (`time_rule.countdown`, 0x317E92) stores a countdown of 0 ms in such a match, the config's in any other. |
| `rust/patches/src/mouse_acquire.rs`, `src/mouse_acquire.toml`, `src/vostok/mouse_device.rs`, `check_mouse_acquire_026g.py` | Patch 202: a line in `srp_patches.<run>.log` when the game cannot take the mouse, with the reason, and one when it has it again (`../docs/notes/client_patch.md` 3.106): three lohooks in mouse::execute (`mouse.read` 0x3B96DE, `mouse.read_failed` 0x3B9704, `mouse.acquire_join` 0x3B97E8) keep the poll's last outcome and log a change only: the failed Acquire's or read's code (dinput.h's name, hex), the device's level (exclusive or not) and the window in front (GetForegroundWindow against the device's); a log line only; its check runs execute whole in both exes, the device stubbed (needs Unicorn) |
| `rust/patches/src/raw_mouse.rs`, `src/raw_mouse.toml`, `src/vostok/raw_mouse.rs`, `check_raw_mouse_026g.py` | Patch 271: the mouse read from Windows' raw input, its DirectInput device never acquired (`../docs/notes/raw-mouse.md`): `mouse.poll` 0x3B96CC hands mouse::execute the raw input packets that came since the last poll (taken off a message-only window of the polling thread's, a WM_INPUT at a time with PeekMessageW at every poll: the thread owns that window, and its key state, which the engine's text input reads, follows the keyboard only as it reads its queue) in place of GetDeviceState's state, `mouse.level` 0x3B9821 and `mouse.activate` 0x3B95C6 skip set_exclusive's and on_activate's asks for the device, `window.unhandled` 0x18444 takes the game's window's WM_KILLFOCUS; where the engine wanted the exclusive level, while the game is in front, the cursor is pinned to the middle pixel of the window's client area (ClipCursor) and the mouse registered again with RIDEV_NOLEGACY | RIDEV_CAPTUREMOUSE while it is (no click reaches or activates another window, as the exclusive DirectInput level), or confined to that area while a match draws its own cursor where the system's is (the static game 0xA96848: the world active +D4h and the hud's cursor +2DCh or the main menu +44h shown; the kits, the Tab list, the Esc menu); when Windows refuses raw input the engine's DirectInput code runs as before; the log's `raw_mouse: state:` lines say every change of the keyboard focus, the clip, whose the clicks are and the game's three bytes, a silence of the mouse of 300 polls with the game in front (a registration that is not the inbox's made the inbox's again) and a button handed the game held 1800 polls; its check runs the four functions whole, the device and user32 stubbed (needs Unicorn) |
| `rust/patches/src/reload_commit.rs`, `src/reload_commit.toml`, `src/vostok/reload.rs`, `check_reload_commit_026g.py` | Patch 205: a magazine reload (states 303, 311, 314) loads its magazine at its item clip's `reload_commit` event, the seat (edit list `reload-commit-1.json`), not only at the clip's end, so a reload left after the seat keeps the new magazine (`../docs/notes/reload-commit.md`, `../docs/notes/client_patch.md` 3.107): `reload.listen` 0x30DB0F and `reload.listen_again` 0x30DC7C subscribe a reload state (slot 9 0x310E40) to the channel, `reload.stop_listening` 0x30E476 unsubscribes it, the runtime callback `reload.commit_event` runs the game's own on_animation_end_impl without ending the state, and `reload.load_at_end` 0x310E41 makes its load the same twice as once (a chamber-on-reload gun's round back first); `reload.pick_empty` 0x30FEC9, `reload.pick_empty_hands` 0x30FE24, `reload.pick_two_shells` 0x30F5D7 and `reload.pick_two_shells_hands` 0x30F571 keep a two-clip reload's (314, 311) first pick of its clips (m_index_of_animation_to_wait +134h) after the seat changed the rounds, so an empty reload stays empty; changes the simulation; its check runs the four reload state kinds whole in both exes and slot 8's picks of the two-clip ones before and after the seat (needs Unicorn) |
| `rust/patches/src/key_prompts.rs`, `src/key_prompts.toml`, `src/vostok/key_text.rs`, `check_key_prompts_026g.py` | Patch 212: a text names a key by its action: `{USE}`, `{SCOPE_NEXT}`, `{HIDE_INTERFACE}` are the keys bound to them in the player's language, "unbound" (`st_srp_key_unbound`) for an action without one, and the hud and the lobby are handed their texts again when the bindings change ("Keys in texts" below); expand_text's jne (`EXPAND_TEXT_NAMES`), five lohooks; its check runs translate_text and expand_text whole in both exes (needs Unicorn) |
| `rust/patches/src/upgrade_value.rs`, `src/upgrade_value.toml`, `src/vostok/lobby_call.rs`, `check_upgrade_value_026g.py` | Patch 207: the lobby movie's `srp_set_upgrade_value(host, upgrade, value)` (the Attachments window's Left/Right toggle of a second sight) becomes the decal editor's lobby request `46 05 <kit> <host> <upgrade> <u64>` (`../docs/notes/client_patch.md` 3.111): one lohook at lobby_menu::scaleform_callback's start (`lobby.callback`, 0x28C2C0) takes that method (every other call to the game), sends through the game's send_apply_decal (0x270950) for a value 0 or 1 and a host of the inventory whose weapon kit holds that second sight, and gives the client's copy of the host the kit with the new side; another value: nothing sent, one log line |
| `rust/patches/src/material_bounds.rs`, `src/material_bounds.toml`, `src/vostok/material.rs` | Patch 193: game_material_manager::material_pair (0x306D50) takes an id past its 128 material slots as the default material's, the answer it gives an empty slot, instead of reading past its tables (`../docs/notes/footsteps.md`, "Material ids past the table"): one lohook at its start (`material_pair.entry`), every caller's pair through it; the patch log says so at the 1st, 10th, 100th, .. of a run |
| `rust/patches/src/constant_upload.toml`, `constant_upload_026g.asm`, `check_constant_upload_026g.py` | Patch 134: shader constants cost the render thread less, the same bytes on the GPU: shader_constant_buffer::set_memory (0x11B5A0) copies 16 bytes at a time, not one, and update (0x3DDFD0) maps a buffer only when its bytes differ from the ones it last uploaded (four `code` hooks); its check runs set_memory on 4000 made-up cases in both exes (every register, XMM0..7 and the memory alike), the constructor, and 150 draws over four buffers with a model of the device context (the GPU's bytes after every update alike) (needs Unicorn) |
| `rust/patches/src/animation_layers.toml`, `animation_layers_026g.asm`, `check_animation_layers_026g.py` | Patch 296: computed_local_bone_matrix (0x3B23A0), a bone of a pose, walks the pose's animations once for the bone and makes each layer from the ones that reach it, not one walk a layer, three allocations a walk and the three mixes for an empty layer; the same floats (a `code` hook, the game's own join of the layers); its check runs the function with and without the hook in the same build on made-up poses (needs Unicorn) |
| `rust/patches/src/quaternion_angles.toml`, `quaternion_angles_026g.asm`, `test_quaternion_angles_026g.c` | Patch 299: quaternion::quaternion(float3 angles) (0xED2E0), every animation of every bone, makes its six sines and cosines in one pass, the x and y halves in the lanes of SSE2 doubles, one reduction a half for both kernels: patch 136's floats (its six `call` hooks dropped), the game's halving and combination (a `code` hook); its native test checks every float against the x87, `check_animation_math_026g.py` the function in both exes (needs Unicorn) |
| `rust/patches/src/box_transform.toml`, `box_transform_026g.asm`, `check_box_transform_026g.py` | Patch 235: aabb::modify (0xF1FD0), a box moved by a transform, without a branch per term, the same floats (a `code` hook); its check runs the function in both exes on rotations and on boxes and transforms of every float kind, with and without FTZ and DAZ (needs Unicorn) |
| `rust/patches/src/frustum_test.toml`, `frustum_test_026g.asm`, `check_frustum_test_026g.py` | Patch 220: the render's frustum test of a box (cuboid::test_inexact 0xF2BC0) four planes at a time in SSE registers, the same verdicts (a `code` hook); its check runs the function in both exes on the game's frusta and on made-up planes and boxes of every float kind (needs Unicorn) |
| `rust/patches/src/matrix_setup.toml`, `matrix_setup_026g.asm`, `check_matrix_setup_026g.py` | Patch 237: a draw's matrices without stalls, the same bytes: transpose (0x58B70, 70 callers) moves a row at a time through four registers instead of through the stack (eight stalled store forwards a call), and renderer_context::set_w (0x149D10, before every draw) makes m_wv, m_wvp and m_wv_inverted_transposed in the context's own fields with the game's multiply_affine, mul4x4 and try_invert, without its six 64-byte `rep movs` copies, and transposes the four matrices with SSE shuffles, then runs its own constant sets (two `code` hooks); its check runs both on made-up matrices of every kind of float in both exes (memory and registers alike) (needs Unicorn) |
| `rust/patches/src/tank_place.toml`, `tank_place_026g.asm`, `check_tank_place_026g.py` | Patch 254: six quick places in all, the oxygen tank's among them (`../docs/notes/quick-slots.md`; the owner, 2026-11-29: "the idea is to have total 6 slots including oxygen tanks"): inventory::setup_from_profile's count of the artefact containers (min(artefact slots, 13h - the first quick slot with no item)) is at most 12h - that slot with an oxygen tank in the back slot (its vtable 0xA1C874), so the tank and every container have a quick key; one `code` hook at the count's store (0x2FD29F, back at 0x2FD2A5); its check runs setup_from_profile's end in both exes for every first slot and count, the back empty, a backpack, a tank (needs Unicorn). srp fills five pockets at most beside a tank (`KitLayout`) |
| `rust/patches/src/quick_keys.rs`, `src/quick_keys.toml`, `quick_keys_026g.asm`, `src/vostok/quick_keys.rs`, `../crates/quick-order` | Patch 256: any quick place on any quick key (`../docs/notes/quick-slots.md`, "Any place on any key"; the owner, 2026-11-29: "the idea is to move them all around somehow"): srp's options carry each kit's order (srp's block entry 9, `quick_order::Order`); the local game maps the six quick keys' bits to the walk ordinals of their places at the input builder's end (before patches 252, 206, 149, 78: the input stays the game's ordinals, nothing of the match changes) and draws hud cell n from the place on key n (quick_slots.activity before patch 77; a key without a place an empty cell, game_world_ui::clear_quick_slot 0x23A380; a `code` hook at 0x23B79B lets the loop pass the walk's end) |
| `rust/patches/src/replay_controls.rs`, `src/replay_controls.toml`, `src/vostok/ui.rs` (`GameWorldUi::at_replay_advance`, `at_between_ticks`, `replay_controls_shown`) | Patch 257: a replay's controls advanced only while they are shown: update_ui's 25 Hz tick passes the replay movie's advance while show_replay_ui has it hidden (`update_ui.replay_advance` 0x23B4E9, the hud's +2DDh), as the game does for its cursor (+2DCh); on the first frame they are shown behind the match the tick runs at once (`update_ui.between_ticks` 0x23B254); rendering only |
| `rust/patches/src/hold_keys.rs`, `src/hold_keys.toml`, `src/key_bindings.rs`, `src/vostok/input.rs` (`KeyAction`, `InputHandler::push_event`), `src/vostok/settings.rs` (`MenuKey`, `Menu::match_action`), `check_hold_keys_026g.py` | Patch 258: a key's tap and its hold are two bindings (`../docs/notes/quick-slots.md`, "Tap and hold"; the owner, 2026-11-29: "holding the pressed button like in new stk2", "this allows a single button to be reused for multiple things"). A hold binding gives a keyboard key a second action, fired when the key stays down the player's hold time (the Settings' "Key hold time" slider, `srp_hold_time` in user.cfg: 0.2 to 1.0 s in steps of 0.05 s, 0.4 s by default, `HOLD_TIME_MS`, a default the owner can change; no hold is bound by default); released before that, the key's own action fires at the release. Decided in the local game at player_input_handler::on_keyboard_action once the binder answered (`hold_keys.key` 0x23FE37): a key with a hold whose own action is a press (a quick use, an item key, the grenade, spot, a weapon slot, reload) or none is its machine's (one enum, one transition function over down, held tick, up, the frame's end and a rebinding), its own event is not pushed (the function's exit 0x23FF3E) and the tap's or the hold's events go into the handler's ring as a key's do (push_back 0x242580, process_dependent_actions 0x240170); a key with no hold, or held down for its own action, runs the game's code untouched. `hold_keys.frame` (on_after_processing 0x241170) ends each frame: a key not heard of in it (the focus lost, the menu, the match's end) is up with nothing fired. The hold table is user.cfg's `srp_hold_binds`, read once after the file ran, set from the Bindings window (`srp_hold_wait`, `srp_bind_hold`, `srp_move_hold`, `srp_unbind_hold` at `options.callback`; the awaited key at `options.key` 0x2015E3) with the holds' lines in `root.srp_keys`; the hud is told `root.srp_hold_charge(place, permille)`. Only the input bits a key makes change: nothing of a match, the server or a world (no `simulation_changes.tsv` row). `client_patch.md` 3.120. Built; no check run on the final code and not played |
| `rust/patches/src/quiet_steps.rs`, `src/quiet_steps.toml`, `src/vostok/step.rs` (`StepSound`) | Patch 259: quiet steps, the boots' roll 1410-1414 (`../docs/notes/footsteps.md`, "Quiet steps"): at `step.sound` (0x248BEC, on_step before emit_and_play_once's position is pushed) a walker's point step sound plays on the line from this game's listener through the step, 1 / (1 - q) times as far (q his kit's `srp_quiet_steps_modifier`, patch 229), so every listener hears it 1 - q as far; sound only |
| `rust/patches/src/shell_reload_aim.rs`, `src/shell_reload_aim.toml`, `src/vostok/reload.rs` (`Player::reloading_round_by_round`), `check_shell_reload_aim_026g.py` | Patch 272: an aim held since a round-by-round reload began does not end it (`../docs/notes/client_patch.md` 3.125): the pump and bolt guns' reload (weapon_core_shotgun_reload_state, vtable 0xA1C0B8) ends once a round is in when the input aims (0x339DE0, 0x339EE0), and an aim held or toggled on when the magazine ran dry still aims, so it loaded one round. At `input_builder.end` (order 2) the player's own game takes bit 80h out of its input while his gun is in that reload and the aim has been on since the reload's first input; let go and pressed again, it ends the reload as before. No simulation change. Checked with `check_shell_reload_aim_026g.py` (Unicorn); not played |
| `rust/patches/src/borderless.rs`, `src/borderless.toml`, `src/vostok/display.rs`, `src/hud_options.rs` (`BORDERLESS`), `../flash/main_menu/src/SrpBorderless.as`, `check_borderless_026g.py` | Patch 275: borderless fullscreen (`../docs/notes/borderless.md`, `../docs/notes/client_patch.md` 3.126): with the Graphics tab's "Borderless" (`srp_borderless`, read with the Renderer at the start) the fullscreen is a popup over the fullscreen output's monitor, not topmost, with no SetFullscreenState: show (0x3CF600) and set_size's fullscreen branch place it, apply_fullscreen_state, minimize and present's fullscreen check ask DXGI nothing. A start in fullscreen with Windows' DXGI makes a flip-model swap chain (two buffers, FLIP_DISCARD, ALLOW_TEARING where the factory has it; refused: the engine's own), its ResizeBuffers given the flag, its Present DXGI_PRESENT_ALLOW_TEARING at sync interval 0 and the backend's targets bound again after. The back buffer keeps r_resolution: the cursor (0x25E4B0, 0x29A680) and the window's client size (0x18D60) are the back buffer's while the window covers its monitor. Off: the engine's own. No simulation change. Checked with `check_borderless_026g.py` (Unicorn); not run on Windows, not played |
| `rust/patches/src/switch_form.rs`, `src/switch_form.toml`, `src/vostok/lobby_call.rs` (`LobbyInventory::switch_form`), `src/vostok/lobby.rs` (`sending`), `engine_026g.tsv` (`engine_new_packet`, `engine_enqueue`) | Patch 276: the lobby movie's `srp_switch_form(item)` (the Keeper helmet's Close visor / Open visor, `../docs/notes/visor-switch.md`) becomes srp's lobby request `46 0B <u32 item>` (`../docs/notes/client_patch.md` 3.127): a second lohook on `lobby.callback` (0x28C2C0, after patch 207's, orders 1 and 2) takes that method and, for one whole-number argument that is an item of the inventory while the lobby connection is up, begins the request on the lobby client's match client (lc+8, match_client::new_packet 0x37A0E0 with 46h), writes `0B` and the item by the game's field writers (0x1F3DE0, 0x1F48A0) and queues it (match_client::enqueue 0x379640). The server swaps the item's form and sends the account; the client's inventory is not touched. Nothing a match computes. Built, no check yet, not played |
| `rust/patches/src/perf_readout.rs`, `src/perf_readout.toml`, `src/vostok/perf.rs`, `src/hud_options.rs` (`PERF_READOUT`, `running_frame_limit`), `../flash/hud/src/survarium/controls/PerfReadout.as`, `engine_026g.tsv` (`engine_get_thread_times`, `engine_open_thread`, `engine_swap_chain_get_device`, `engine_dxgi_device_get_adapter`, `engine_adapter3_query_video_memory_info`, `engine_dxgi_release`), `engine_dxgi_get_parent`, `sites_026g.tsv` (`renderer.presented`, `renderer.frame_synced`), `fields_026g.tsv` (`res_render_output.sync_interval`), `src/screenshot.rs` (`saves`), `src/frame_limit.rs` (`waited`) | Patch 285: the performance readout (`../docs/notes/perf-readout.md`): with Settings, Graphics, "Performance readout" ticked (a row under the quality rows, `../flash/main_menu/src/survarium/menu/Settings.as`) (`srp_perf_readout`, patch 83's settings, at once), each second the match hud shows under the fps and ping line the frame rate, the mean and worst frame time, the time in Present (`render_output.present`, order 5, to `renderer.presented` 0x13DD4B) and the wait for the GPU (to `renderer.frame_synced` 0x13DE5F, past r_gpu_sync's event_query::wait), the render thread's share (the second less those and patch 255's waits) and the logic thread's (GetThreadTimes), a frame patch 152 saved a screenshot in left out, the video memory used of its budget (IDXGIAdapter3::QueryVideoMemoryInfo of the swap chain's adapter, Windows 10 and DXVK; wined3d's guessed budget names no verdict) and the limit in words (frame rate limit, video memory, GPU, vertical sync, a frame limit or vsync outside the game, GPU or vertical sync under DXVK, CPU game thread, CPU render thread, none), then the worst of the last 60 seconds in the same words and a graph of them (a bar a second: its worst frame, coloured by its limit); one readout in ten to `srp_patches.log`, and every drop (a worst frame twice the minute's median and 8 ms over it) at once. Off: each hook reads the setting and returns. Since patch 286's extension the render thread's wait for the logic thread's frame (`render_channel.wait` 0x2135D to `render_channel.waited` 0x213A1 in render_process_commands) is measured apart and out of the render share (30 % of it names the game thread), and the logic thread counts its frames and its move's rollbacks (`world_core.rollback` 0x2D2FE3) for patch 286. Nothing a match computes. Unit tests of the readout (`cargo test -p patches perf_readout`); not run on Windows, not played |
| `rust/patches/src/perf_collect.rs`, `src/perf_collect.toml`, `src/hit_registration.rs`, `src/hit_marker_walls.rs` (the marker's count), `src/packet_recovery.rs` (`on_closed`), `src/vostok/packet_recovery.rs` (`Connection::flush`), `src/vostok/hit_marker.rs` (`emitted`), `src/vostok/world_event.rs` (`sealed_hit`), `src/vostok/world.rs` (`sealed_time`), `src/hud_options.rs` (`PERF_COLLECT`), `src/vostok/run_log.rs` (`Kind::PERF`, `create_next`), `engine_026g.tsv` (`engine_match_packet_flush`, `engine_timer_ms`), `sites_026g.tsv` (`bullet.emitted`, `hud.world_event_hit`), `../crates/srp-validate/src/perf_report.rs`, `../crates/srp-validate/src/hit_report.rs`, `../servers/match-server/src/v026g/client_report.rs` (`Kept`, `perf_line`, `hits_line`), `../../release/perf-table`, `launcher/` (patch 18), `Skhid-collect-logs.cmd` | Patch 286: the launcher's "Measure performance" (`srp_perf_collect`, written by the launcher's settings gear's menu, launcher patch 18; `../docs/notes/perf-readout.md`, "Collected"): with it on, patch 285 measures and every match's seconds go to `game\logs\srp_perf.<start>.log` (a header, then a row a second of small numbers and the limit's letter; the oldest past 100 files or 500 MiB deleted), a match's options read (`static_info.options_read`, order 10) starting one, each match frame (`player_icons.update_start`, order 10) writing the seconds measured since, and the match's close (`match_recovery.close`, order 8) sending the summary (client report kind 6: fps median and 1 % low, worst frame, seconds by limit, drops, renderer, resolution, preset, revision; bounded, refused whole by the parse) which the server logs in `logs/perf.log`; Skhid-collect-logs.cmd takes the files. Since its extension (`../docs/notes/perf-readout.md`, "Why the summary never came"): the summary (version 2) and the hit registration (kind 8) are told cumulative each minute (`game.tick`, order 9) and at the close, packet_recovery's last close hook (order 11) hands the queued reports to the link before close_current_match(3)'s on_finish_match disconnects it (it dropped every close-time report of a match played to its result); the join (before the first world, `world_load.loaded`, and 10 s after) is kept apart; the played seconds add frames over 33/50/100 ms, fps by players present (1-4 .. 17-20), the game thread's CPU ms a frame, the render thread's wait for it, rollbacks and re-run ticks a second (mean, worst minute) and the capped seconds' render and GPU shares; the file (`srp_perf 2`) the per-second columns; replays recorded too (`replay.options_read`, logged at `game_world.deactivate` with the carriers in hex); the server keeps a connection's newest and logs one line each (`logs/perf.log`, `logs/hits.log`), `release/perf-table` reads them. Nothing a match computes. Unit tests (`cargo test -p patches perf_collect hit_registration`, `cargo test -p srp-validate perf_report hit_report`, the match server's `client_report`); a headless replay; not played, not run on Windows |
| `rust/patches/src/input_timeline.rs`, `src/input_timeline.toml`, `src/vostok/match_input.rs`, `src/vostok/input.rs` (`InputHandler::turn`, `Rotation::values`), `../crates/srp-validate/src/timeline.rs`, `../servers/match-server/src/v026g/client_report.rs` (`Timeline`) | Patch 316: a match's input timeline, for diagnostics (`../docs/notes/match-input-timeline.md`): from the connection's first world (`world_load.loaded`, order 10) to the match's end (`game_world.finish`, order 2) or close (`match_recovery.close`, order 9), each key the game world is given pressed or let go (`tab_cursor.key`, order -1: bound or not, by its DirectInput code; none reaches it while the chat, the console or the menu has the keyboard), each mouse button pressed or let go and the mouse's movement while the view follows it (`mouse.read`, order 1; patch 202's line order 0), and the turn of each frame's input (`input_builder.end`, order 4), timed by the match's clock (the world core's time); nothing while the game counts a text input open (game +586Ch). A second at a time (mouse summed, turn summed, its events with their milliseconds) into pieces of one carrier (client report kind 7, at most 255 a match), each sent as soon as it is full (`game.tick`, order 11) and the last at the end or close; the server gathers a connection's pieces and logs one line in `logs/timeline.log`. Nothing a match computes. Unit tests (`cargo test -p patches input_timeline`, `cargo test -p srp-validate timeline`, the match server's `client_report`); not played, not run on Windows |
| `rust/patches/src/task_join.rs`, `src/task_join.toml`, `src/vostok/tasks.rs`, `check_task_join_026g.py` | Patch 319: a join of the engine's tasks returns only when every direct child of the list has ended (`../docs/notes/client_patch.md` 3.140): a lohook over thread_pool::wait_for_task_list (`tasks.wait`, 0x10D530, out by its `ret 4`) runs the list's children here (execute_children 0x10D450), then waits on the thread's event through the engine's wait (0xED210) and reads the count again after every wake (the game waited once, and a set left by an earlier join returned it with children running: #2899); it gives the thread its current task back (tls +10Ch, which a child run by the joiner leaves 0) and returns at once for a null list; the list must outlive the join (a child finishes its bookkeeping on it after its decrement) and a join covers direct children only; patches join with `vostok::tasks::join_own_tasks` (no list to name); the bullet manager's and the texture streaming's joins, and `mt_player_draw`'s; nothing a match computes; `tools/check task-join` (Unicorn), `cargo test -p patches task_join` |
| `rust/patches/src/input_list_room.rs`, `src/input_list_room.toml`, `src/vostok/input_lists.rs`, `check_input_list_room_026g.py` | Patch 318: a match's world keeps 512 input events and 128 inputs of each place, not 27, from rooms of the process heap freed with the lists (README "Room for a match's inputs"; `tools/check input-list-room`) |
| `rust/patches/src/own_input.rs`, `src/own_input.toml`, `src/vostok/own_input.rs`, `check_own_input_026g.py` | Patch 351: an own input whose tick is 150 ms or more behind the frame that would send it goes on the last tick before that frame, where the game sends it; under that the game's own tick (README "An own input after a long frame", `../docs/notes/client_patch.md` 3.143). Sites `own_input.snap_tick` (0x2D4EFB) and `own_input.kit_snap_tick` (0x2D503B) |
| `rust/patches/src/history_depth.rs`, `src/history_depth.toml`, `sites_026g.tsv` (`match_core.history_sized`), `check_history_depth_026g.py` | Patch 353: a game keeps 21 states of its world, a second, where it kept 11 (README "A second of kept worlds"; `../docs/notes/resync_line_loss.md`; `tools/check history-depth`): the server's answer on an own input that came late is taken up to 950 ms after the input's tick, not 450. The event horizon stays 500 ms; nothing a match computes |
| `rust/patches/src/late_relay.rs`, `src/late_relay.toml`, `src/vostok/input_age.rs`, `sites_026g.tsv` (`change_input.player_age`, `change_input.profile_age`), `fields_026g.tsv` (`core_world.newest_state`, `history_item.older`, `change_input_body`, `change_profile_input_body`), `check_late_relay_026g.py` | Patch 354: an input from the server that comes after the event horizon is played at its tick while the world keeps a state from before it, not moved to a tick of this game's own (README "A late relay at its tick"; `../docs/notes/resync_line_loss.md`; `tools/check late-relay`). With patch 353's 21 states: up to 950 ms after the tick. The server's rule on how late an input may be relayed at its tick is not changed; nothing a match computes |
| `rust/patches/src/pool_upload.rs`, `src/pool_upload.toml`, `src/vostok/memory.rs` (`upload_range`), `engine_026g.tsv` (`engine_context_update_subresource`) | Patch 277: a static vertex or index buffer's bytes go into its range of the geometry pool with one UpdateSubresource of the chunk's D3D11 buffer (`../docs/notes/client_patch.md` 3.128): the game copied the whole chunk (4 or 1 MiB) into the pool's staging buffer, mapped it for writing, which waits for the GPU, and copied it all back, for every buffer. One lohook at hw_buffer_pool_chunk::allocate_range's commit (`pool_upload.commit` 0x3D3E5A, exit past the copy 0x3D3E8B), under the pool's lock as the game's copy; the chunk marked changed as the game marks it. A model's load, a joining player's kit included, no longer waits for the GPU; the same bytes drawn; nothing a match computes |
| `patch_026g.py` (`ENGINE_ARENA`) | Patch 260: the "engine" arena is 512 KiB, not 64 (`../docs/notes/client_patch.md` 3.123). vostok::resources::query_mount_archive (0xE7EF0) takes 3E0h bytes from it for every archive mounted, so resources.db and 63 `resources.db.patch_<n>` files filled it and the next mount ended the game at its start (`not enough memory for arena [engine]`; met 2026-11-29 on a local setup with 63 patch files). The size `mov dword [esp+0D8h],10000h` at 0x13A58 in engine_world's constructor becomes 80000h: room for the 255 patches patch 27 mounts at most, twice over. Built; no check run and not played |
| `rust/patches/src/replay_map.rs`, `src/replay_map.toml`, `src/vostok/ui.rs` (`GameWorldUi::at_enemy_ids`), `check_replay_map_026g.py` | Patch 135: a replay shows every enemy, spotted or not (`../docs/notes/replay-map.md`): its dot (update_minimap_players' spotted test, 0x239505), its marker and red name with Alt (render_name's, 0x1F2B50), the icons movie told `root.srp_show_enemies` before initialize_match's enemy list (0x235709); a replay known by the game's network client's class (`vostok::world::Playback`), no state of its own; its check runs the three sites in both exes (needs Unicorn) |
| `rust/patches/src/replay_keys.rs`, `src/replay_keys.toml`, `src/vostok/world.rs` (`GameWorld::replay_player`, `places_in_match`), `src/vostok/keyboard.rs` (`GameWorldKey::replay_player`) | Patch 140: a replay's keys and the followed player's return (`../docs/notes/replay-keys.md`): at on_keyboard_action's start (0x25CD00) a key that goes down in a replay is kept, and at the frame's end (game_world::tick after the move, 0x1F7C3C) the replay player movie is told it (`root.srp_key`) and, when they changed, the places in the match (`root.srp_places`); a replay known by the game's network client's class, as patch 135 |
| `rust/patches/src/console_where.rs`, `src/console_where.toml`, `src/vostok/console.rs`, `check_console_where_026g.py` | Patch 133: the console command `where` (`~`, then `where`) prints the camera's character's place and look, one line to the console, to `Survarium_<user>.log` (the game's log, channel `game`) and to `srp_patches.log`: `where: map <project> (id <maps_dict id>) pos <x y z> [eye <x y z>] dir <x y z> yaw <deg> pitch <deg>` (`map` the loaded match's project as the data names it, e.g. `v021d_level_03/day_2`, and its maps_dict id, `map -` in the lobby or with no world; `pos` the player's simulated place, the map projects' coordinates; `eye` the camera's place when it is not `pos`; `dir` the view's forward, a unit vector; yaw from +Z towards +X, 0 to 360; pitch above the horizontal; "(N s ago)" for a view older than a second, "no camera yet" before any). The player is the one the camera is on (update_camera's: a spectated or replayed one too); always on. A cc_delegate of ours registered at on_configs_loaded's start, its vtable a generated copy of cc_delegate's with execute ours; the view kept by a lohook after update_camera's view update (0x1F3650); the line through the game's own log helper (0x111C90, 0x111D10). Its check runs the registration, update_camera and console_commands::execute in both exes (needs Unicorn; `../docs/notes/client_patch.md` section 3.81) |
| `rust/patches/src/console_scroll.rs`, `src/console_scroll.toml`, `src/vostok/console_view.rs`, `check_console_scroll_026g.py` | Patch 159: the console's output scrolls (`../docs/notes/console-scroll.md`): the wheel three lines a notch, Page Up and Page Down a page, End (Ctrl+End) and Enter back to the newest line, as does opening the console; scrolled up, the view stays as new lines come in. Lohooks at console_impl::on_keyboard_action (0x1EAA0), game_console::on_mouse_move (0x1C810) and game_console::on_activate (0x1C760) move the engine's own scroll view (its follow flag and its pad); the history is the run's whole log, which the console reads; its check runs the three functions on the game's own scroll view in both exes (needs Unicorn) |
| `rust/patches/src/collision_view.rs`, `src/collision_view.toml`, `src/vostok/shape.rs`, `src/vostok/debug_lines.rs`, `check_collision_view_026g.py` | Patch 156: the console command `collision` (`~`, then `collision`, or `collision walk`, `shot` or `solid` for what stops walking, bullets and the camera, or both, `collision anomaly` for the damage zones; `collision players` and `collision artefacts`, by name only and read again every frame, for each player's bodies in the physics world (the character controller's capsule cyan, the hit model's shapes yellow; not a body the eye is inside) and for the anomalies' artefact containers (yellow with an artefact a use takes, orange with one still appearing, dim empty)) draws the level's collision geometry near the camera as lines, each group in its own colour (walk green: invisible walls and lids; shot magenta: camera walls, hittable meshes; solid white): a mesh's triangle edges, boxes, spheres, capsules and cylinders as they stand, within 20 m (10 m, 5 m where that is over 65536 lines, their 2 MiB VirtualAlloc'd once), and prints the options and a line a group with its count (`../docs/notes/collision-view.md`); a player's bodies only by `players`, nothing else that moves; the whole command (lines and `fill`, the surfaces filled) only in a private room's match, which the server says with srp's block's tag 8, or in a replay; five lohooks (configs.start, the two options reads, camera.viewed, renderer::render's depth-tested debug lines), the cc_delegate copy and a btTriangleCallback copy for the mesh's BVH query; its check runs the command, update_camera over a made-up physics world and the render site in both exes (needs Unicorn) |
| `rust/patches/src/console_paste.rs`, `src/console_paste.toml`, `src/vostok/text_edit.rs`, `src/vostok/clipboard.rs`, `check_console_paste_026g.py` | Patch 157: Ctrl+V (and Shift+Insert) pastes the clipboard's first line at the caret of the console's line (`../docs/notes/console-paste.md`): a lohook at the engine's stub `ui_text_edit::paste_from_clipboard` (0x3482C0); printable ASCII only, cut to the line's max length; its check makes a text edit with the game's own code and takes every key through its bindings in both exes (needs Unicorn) |
| `rust/patches/src/head_clearance.rs`, `src/head_clearance.toml`, `src/vostok/camera.rs` (`given_eye`), `check_head_clearance_026g.py` | Patch 158: the first-person eye stays out of the level's surfaces (`../docs/notes/head-clearance.md`): a lohook at update_camera's eye (`camera.eye`, 0x1F3643, after the ragdoll's), for a living player's own eye in modes 0 and 4: one ray from 0.4 m under the eye over the body's axis to 0.12 m past the eye against the level's shot collision; a hit puts the view's eye 0.12 m short of it at once, eased back at 6/s; the view alone, nothing a match computes; its check runs update_camera in both exes (needs Unicorn) |
| `rust/patches/src/aim_pose.rs`, `src/aim_pose.toml`, `src/vostok/aim.rs`, `check_aim_pose_026g.py` | Patch 172: the aimed view is aligned to the gun's idle pose, as 0.45a6's (`../docs/notes/aim-pose.md`): a lohook in process_hands_ik before its calculate_aim_alignment (`hands_ik.aim_alignment`, 0x295AA5) moves the weapon's aim locator from its bone into the model at the idle pose, the first aimed frame the idle clip alone poses the gun; a fire clip's kick of that bone is then seen in sights and scopes; drawing only, nothing a match computes |
| `rust/patches/src/quiet_log.rs`, `src/quiet_log.toml`, `src/vostok/game_log.rs` | Patch 174: the engine's log (and the console, which shows it) without the engine's lines that tell nothing: a lohook at logging::log_message's start returns at once for seven known formats (README, "The engine's log without the lines that tell nothing") |
| `audio_device_026g.c`, `audio_device_026g.h`, `audio_device_engine_026g.c`, `test_audio_device_026g.c` | Patch 100: the sound follows the audio output device (XAudio2's engine and voices proxied, made again on the default device after a lost device or a new default); the test runs the core on i686 under the sanitizers against a made-up XAudio2 that keeps its rules (no Unicorn) |
| `rust/patches/src/sound_voices.rs`, `src/sound_voices.toml`, `src/vostok/voices.rs`, `check_sound_voices_026g.py` | Patch 96: shots no longer go silent under heavy fire (`../docs/notes/sound_voices.md`): the game world's sound scene has 1024 sound instances and propagators (`SOUND_POOLS`, game_world::load 0x1F8DB6/0x1F8DBD), and a sound refused a voice takes the voice of the quietest one playing when that one is less than half as loud (a lohook after create_sound_voice, 0x5CAB0), and the source voice walk is bounded to one pass (`sound_voices_026g.asm`, 0x5E5E7, 0x631D9, 0x59F8E); the check runs the voice loop from that site on made-up scenes with a model of the world's voice pool, and the self-test's `test_sound_pools` (needs Unicorn) |
| `check_stage_focus_026g.py` | Runs the original's and patch 52's Stage focus getter (Scaleform's `stage.focus`, 0x771FA0) on a made-up movie: focused objects of each kind, none, one without its ActionScript object (the lobby's crash of 2026-10-22) (needs Unicorn) |
| `rust/patches/src/language.rs`, `src/language.toml`, `src/vostok/language.rs`, `languages_026g.rs`, `check_language_026g.py` | Patch 79: the game language is a setting kept in user.cfg (Settings, Gameplay, Language; `../docs/notes/language-option.md`): three lohooks (`sites_026g.tsv`); `languages_026g.rs` is generated from `localization_026g.py`'s registry; its check runs each hook from the game's code on made-up objects, the original beside (needs Unicorn); the movie's harness is `../scripts/language-option/check.sh` |
| `rust/patches/src/tab_cursor.rs`, `src/tab_cursor.toml`, `src/vostok/hud_input.rs`, `src/vostok/keyboard.rs`, `src/vostok/lobby.rs`, `check_tab_cursor_026g.py` | Patch 86: Ctrl on the Tab list shows a cursor, and its rows' menu sends the lobby's friend request (`../docs/notes/tab-cursor-friends.md`): two lohooks (`sites_026g.tsv`); its check runs both from the game's code on made-up objects, the original beside (needs Unicorn); the menu's harness is `../scripts/tab-row-menu/check.sh` |
| `rust/patches/src/music.rs`, `src/music.toml`, `src/vostok/sound.rs`, `src/vostok/resources.rs`, `check_music_026g.py` | Patch 88: the music (`../docs/notes/music.md`): the menus' and the maps' themes in a sound scene of its own, kept active and faded by the sound thread; its query callback the framework's first `callback` hook (handed to query_resources at run time, no site rewritten). The check runs its seven lohooks and the callback through the game's own boost invoker, bind, config lookups and add_scene_to_active (needs Unicorn) |
| `rust/patches/src/game_volume.rs`, `src/game_volume.toml`, `src/vostok/sound.rs` (`GeneralPass`), `check_game_volume_026g.py` | Patch 144: the Settings' Game slider (`../docs/notes/game-volume.md`): `s_ingame_volume` registered, and the sound tick's general pass ours: every active scene at General x Game, the music's bus at General alone. The check runs the general pass of the original and of the build on made-up scenes and submix voices, and the variable through the game's lookup and setter (needs Unicorn) |
| `rust/patches/src/hud_options.rs`, `src/hud_options.toml`, `src/vostok/settings.rs`, `src/vostok/renderer.rs`, `check_hud_options_026g.py`, `../scripts/dxvk-loader/` | Patch 83: the Settings' HUD group (the hit marker list: All hit markers, Kill marker only, Hidden hit markers; "Hide player scores", the crosshair list's Hidden), settings kept in user.cfg (Settings, Gameplay; `../docs/notes/hide-hit-markers-scores.md`), the Gameplay tab's field of view (`uro_fov`, patch 22's variable: `root.srp_slider_option`), and the Graphics tab's Renderer (`srp_dxvk`): at the process's start (`memory.allocate_arenas`) user.cfg read, the Vulkan look (one vendor's drivers at a time, `VK_LOADER_DRIVERS_SELECT` left set to the vendor of the GPU DXVK takes, so its instance loads no other driver into the 32-bit address space; a vendor without a driver has no say; the other vendors' implicit layers, which live in their driver DLLs, turned off by their own `DISABLE_LAYER_*` switches; DXVK's GPU given by two driver packages of its vendor: the one whose manifest alone gives it kept by `VK_DRIVER_FILES` after a last look, else as before) and DXVK loaded from `dxvk\` by full path (dxgi, d3d11, d3d10core, d3d9; not d3d8, which the game never imports) (the game's delayed dxgi, d3d11 and d3d9 bound to them by their module slots), and with it `DXVK_CONFIG` set from the Vulkan options and the frame rate limit (`srp_dxvk_frame_limit`, its limit with DirectX 11 patch 255's; `_low_latency`, `_tear_free`, `_dedicated_gpu`, `_overlay`; on AMD's GPU also `dxvk.enableDescriptorHeap = False`), a failed DXVK start turned off at the login screen (`../docs/notes/dxvk-option.md`; the loader's proof under Wine `../scripts/dxvk-loader/run.sh`), and with DXVK, right before each Present of the game's swap chain (`render_output.present`), a window DXGI refuses (topmost, no frame style: DXVK's fullscreen, set_size's style 0) made a popup, so AMD's driver can make its swap chain (`dxvk-option.md`, "The fullscreen window"), and with either renderer the DirectDraw object the engine's video-memory probe makes and never releases released there (`video_memory.ddraw_probed`), so the GPU's own Direct3D driver it loads (`nvd3dum.dll`, `amdxn32.dll`) does not stay mapped (`dxvk-option.md`, "The address space (SRP-3)"), and with either renderer, each time a fullscreen game's swap chain is made fullscreen again with the focus back (`render_output.fullscreen_back`), the window marked fullscreen for Windows' taskbar (ITaskbarList2::MarkFullscreenWindow), so the taskbar goes under it after Alt+Tab (`dxvk-option.md`, "The taskbar after Alt+Tab"): lohooks, those at a site patch 79 or 65 hooks too after that patch's; `vostok::settings` is the Settings' call, the save of user.cfg and a saved bool, shared with patch 79; its check runs each hook from the game's code on made-up objects, the original beside (needs Unicorn); the movies' harness is `../scripts/hud-options/check.sh` |
| `rust/patches/src/run_logs.rs`, `src/run_logs.toml`, `src/vostok/run_log.rs`, `src/vostok/log.rs`, `check_run_logs_026g.py` | Patch 147: every run's logs in files of their own (`../docs/notes/run-logs.md`): the run's stamp at the process's start (`memory.allocate_arenas`, order 1), the engine's log named `Survarium_<user>.<stamp>.log` (`logging.log_named`), the patches' log `srp_patches.<stamp>[_<n>].log`, both in `game\logs` (the engine's old logs in Documents deleted), the oldest of a kind deleted past 100 files or 500 MiB. The check runs the engine's site on a made-up disk (needs Unicorn) |
| `rust/patches/src/tab_cursor.rs`, `src/tab_cursor.toml`, `src/vostok/hud_input.rs`, `src/vostok/keyboard.rs`, `src/vostok/lobby.rs`, `check_tab_cursor_026g.py` | Patch 86: Ctrl on the Tab list shows a cursor, and its rows' menu sends the lobby's friend request and chat mute (`../docs/notes/tab-cursor-friends.md`, `chat-mute.md`): two lohooks (`sites_026g.tsv`); its check runs both from the game's code on made-up objects, the original beside (needs Unicorn); the menu's harness is `../scripts/tab-row-menu/check.sh` |
| `world_sections_026g.asm`, `check_world_sections_026g.py` | Patch 98: hash()'s world buffer and the upload's are 0xF000 bytes (two immediates), and the history item's six world sections grow on the heap (one jump at the end of its constructor, the arena's block `world_sections.code`); its check runs the constructor, the sections' writers, hash, deserialize and destroy of the game's own code on made-up items, the original beside (needs Unicorn) |
| `rust/patches/src/world_check.rs`, `src/world_check.toml`, `src/vostok/world_load.rs`, `../crates/world-frame`, `check_world_check_026g.py` | Patch 87: a game parses every world it is sent (0xE8) before it loads it, with the match server's own parse (crate `world-frame`: the frame to its end, no slot past 20, no state over the game's buffer, no body over 0xF000 bytes); a refused one is never loaded and the game leaves the match (`../docs/notes/world_frame_check.md`): two lohooks (`sites_026g.tsv`); its check runs both loads beside the original and, with `--drift`, kept worlds and mutated copies through the arena's build against the host's (needs Unicorn) |
| `check_world_roundtrip_026g.py`, `worlds_026g/` | A resync always converges: a late joiner and a resynced game load each recorded world (`worlds_026g/`, 8 dumps of rev41's match 0x1c0ebd31; or any `SRP_SNAPSHOT_DIR` dumps) and save it at once, through every patch hook inside the world's load and save (the 0xE8 preparation, patch 85's record, patch 78's carry); each must write back the bytes it read. Every patch site in a `::serialize` or `::deserialize` function is run there or named with its own check (`../docs/notes/client_patch.md`, "World round trip"; needs Unicorn) |
| `rust/patches/src/animation_id_log.rs`, `src/animation_id_log.toml`, `src/vostok/animation_id.rs`, `check_animation_id_log_026g.py` | Patch 95: a diagnostic (`../docs/notes/animation-ids.md`): an animation pair the registry has no id for (the lookup 0x2D6590 returns 0FFFFh, the rev47 crashes at 0x1F18C8) is logged to srp_patches.log once, with the clips' names, the registry's size and who asked; one lohook (`sites_026g.tsv` `animations.id_missing`); its check runs the lookup in the original and the patched exe (needs Unicorn) |
| `rust/patches/src/drug_interrupt.rs`, `src/drug_interrupt.toml`, `src/vostok/drug.rs`, `check_drug_interrupt_026g.py` | Patch 84: a bullet that hits a player stops the healing drug he is using (`../docs/notes/drug-interrupt.md`): one lohook (`sites_026g.tsv` `player.hit_applied`), the game's own `medkit::set_active(0)` through the engine library; its check runs the hook in the patched exe and the game's set_active(0) in the original (needs Unicorn) |
| `rust/patches/src/breath_hit.rs`, `src/breath_hit.toml`, `src/vostok/breath.rs`, `check_breath_hit_026g.py` | Patch 177: a hit that takes health breaks the victim's breath hold (`../docs/notes/breath-hit.md`): one lohook sharing `sites_026g.tsv` `player.hit_applied` with patch 84 (order 1), which spends the held gun's breath reserve while the gun is holding; the game's own machine goes to short breathing at the gun's next tick. Its check runs the hook and that machine in the patched exe (needs Unicorn) |
| `rust/patches/src/grenade_icons.rs`, `src/grenade_icons.toml`, `src/vostok/grenade_icons.rs`, `check_grenade_icons_026g.py` | Patch 194: the markers over thrown grenades tell a smoke and a toxic smoke apart (`../docs/notes/grenade-icons.md`): a lohook at `grenade_icons.sensed` (player::st_draw once a teammate's grenade takes marker BL) reads the grenade's kind (frag; smoke, its stack's splash_max_damage 0; toxic smoke, its thrower's kit with Toxic Smoke 441) and, when the marker last showed another kind, calls set_hud_icon_type (0x23BEA0) with the player icons movie's MarkerType; a handler at `player_icons.enemy_ids` (order 3) forgets what the markers were told when initialize_match makes them anew. Presentation only. Its check runs both hooks and the game's own set_hud_icon_type in the patched exe (needs Unicorn) |
| `rust/patches/src/shot_protection.rs`, `src/shot_protection.toml`, `src/vostok/protection.rs`, `check_shot_protection_026g.py` | Patch 179: a shot ends the shooter's protection (`../docs/notes/shot-protection.md`): one lohook sharing `sites_026g.tsv` `weapon_stats.fired` with patch 165 (order 1), which makes the shooter's damage model's protection time -1, and one at the effect zone's stores (`effect_zone.protect`), which leaves an ended protection ended. Its check runs both hooks in the patched exe beside the original (needs Unicorn) |
| `rust/patches/src/hand_kill.rs`, `src/hand_kill.toml`, `src/vostok/melee.rs`, `check_hand_kill_026g.py` | Patch 108: a gun-stock hit kills, wherever it lands (`../docs/notes/hand-kill.md`): one lohook on patch 94's `medical.hit` site (ours first in the chain); its check runs the chain in the patched exe (needs Unicorn) |
| `rust/patches/src/trap_stock_hit.rs`, `src/trap_stock_hit.toml`, `src/vostok/trap.rs`, `check_trap_stock_hit_026g.py` | Patch 151: a gun-stock hit disarms a trap (`../docs/notes/trap-stock-hit.md`): one lohook at `booby_trap_core::hit`'s entry (`trap.hit`); its check runs the hit in the original and the patched exe (needs Unicorn) |
| `rust/patches/src/text_input.rs`, `check_text_input_026g.py` | Patch 52: ignore a character event whose Scaleform text field has lost its AS3 receiver; reproduces the PIN-entry crash and checks native register/stack behavior (needs Unicorn) |
| `rust/patches/src/particle_room.rs`, `src/particle_room.toml`, `src/vostok/effect_presenter.rs`, `check_particle_room_026g.py` | Patch 122: the game world's particle presenters hold 32 effects, not six (README "Room for a presenter's particle effects"): five lohooks, a heap room per presenter, no entry for a play into a full list; its check runs the constructors, push_back, deserialize's local list, the swap and a play in the original and the build (needs Unicorn) |
| `weapon_camo_026g.asm`, `weapon_camo_026g.section.bin` | The source of patch 44's code (a weapon wears the camouflage its item holds) and that code assembled for `.srpw` (0xA42A000), the three pages after the death camera's, which `patch_026g.py` reads (a section of its own until 2026-12, now the last three pages of `.srpc`). Assembling the source again gives the same bytes |
| `rust/patches/src/weapon_camo.rs`, `weapon_camo.toml` | Patch 44's part in the baker (Rust, one lohook at `bake.own_camouflage`, 0x12E124): a weapon's bake takes only the camouflage textures its patch names (the colours and the `_smap`, not the `_nmap`, a cloth's weave), never the surface's own `<diffuse>_camo...`; a character part's asks for its own only when the game data has it (else its `_aoac` alone, exit `mask_only` 0x12E1C8: the same bake; `bake_cache` reads the archives' own layers at the start; `../docs/notes/missing-textures.md`); `check_weapon_camo_026g.py` runs the site |
| `research_026g.asm`, `research_arena/`, `../crates/research-rule/` | Patch 53 (Research): four aligned assembly entries, the integer rules in Rust, and the cook, rule slots and UI integration in Rust |
| `link_026g.py` | The arena's linker (below, "The arena"): every block's C and NASM sources compiled to ELF32 objects and linked by GNU ld at `.srpx`'s VA, at every build, its generated sources written first; it prints the blocks and the arena's SHA-256 (`--symbols` every symbol's VA, `--generate` only the generated sources). Needs gcc (`-m32`), GNU ld and NASM 2.16 (`nix develop ./srp-026g`) |
| `section_guard_026g.py` | The section guard of the Unicorn checks (below, "The arena"): `python section_guard_026g.py check_<patch>_026g.py <exe>` runs a check with the built exe's section protections watched, which the checks themselves do not model: a write into a section that is not writable (`.text`, `.rdata`, `.srp`, `.srpc`, `.srpx`), by the emulated code or by a stub of the check, and an instruction run in `.srpd` or `.srpxd` (needs Unicorn) |
| `engine_026g.tsv`, `engine_026g.py` | The engine-function library (below, "Calling the game's functions"): its functions, one row each, and the generator of `engine_026g.h`, `.inc`, `.rs`, `.asm` and `raw_026g.rs` from those rows and the re-kit's ABI rows: written by every build, not committed (the C declarations, their externs for NASM, their declarations for Rust, the Rust patches' `raw`, and the thunks, the arena's block `engine.code`) |
| `check_engine_026g.py` | The library's ABI check: every thunk against the rows and the original exe, and wrong rows it must reject (needs Unicorn; the self-test runs it) |
| `match_keys_026g.asm`, `check_match_keys_026g.py` | Patch 58: the keys 1, 2 and 3 pick a kit while the kits are shown (none for a key pressed before they came or in their first second), and the match chat option (the arena's blocks `match_keys.code` and `match_keys.state`); its check runs the four entries from the game's sites and the game's own input tick, the game's own cc_value<bool> constructor, command lookup and execute on made-up objects (needs Unicorn) |
| `rust/patches/src/voice.rs`, `voice.toml` | Patch 66: safe Rust voice hooks (eleven named lohooks) over Vostok, through the versioned `voice-abi` interface to Rust `skhid_voice.dll` (`../client-voice`): options, push-to-talk, mutes, radio distances, the hud's list of who talks, the Tab menu's voice mute and the options' microphone test (the shared `patches.*` blocks); `cargo test` in `rust/` checks its logic |
| `rust/patches/src/capture.rs`, `src/capture.toml`, `src/vostok/camera.rs` (`Director`, `drawn`), `../scripts/capture/capture.py`, `../servers/match-server/src/bin/srp-map-sur.rs` | Patch 176: a capture run with `SKHID_CAPTURE=<script>`: the camera at the script's poses (`camera.apply`), each pose's scene saved as a PNG, the game ended; started with `-match_replay=` of `srp-map-sur`'s replay of a map with nobody in it, straight into the map (`../docs/notes/capture.md`, "A capture run" below) |
| `rust/patches/src/screenshot.rs`, `src/screenshot.toml`, `src/screenshot/png.rs`, `src/vostok/back_buffer.rs` | Patch 152: two keys save a screenshot as a PNG, F11 the screen and F12 the frame without the interface (`../docs/notes/screenshots.md`): three named lohooks (the keyboard's poll, `render.flash_ui`, the Present), the back buffer read back through Direct3D, the patch's own PNG encoder; `cargo test` in `rust/` checks the encoder (a decoder of its own in the tests) and the request's steps; the two actions' names, keys and Controls rows are patch 62's table (`hide_ui_026g.asm`, `check_hide_ui_026g.py`) |
| `hide_ui_026g.asm`, `check_hide_ui_026g.py` | Patch 62: one key (F9 since patch 152, F11 before; the game's `toggle_replay_ui`, named `hide_interface`) hides the whole interface and shows it again, in a match and in the lobby (the arena's blocks `hide_ui.code` and `hide_ui.state`); and the options' 41st controls row (`hide_ui.data`); its check runs the three entries from the game's sites with the game's own show_ui and get_binded_action, and the options' key list, a key set, the accept and the binder's bind and save, on made-up objects (needs Unicorn) |
| `kill_feed_026g.asm`, `check_kill_feed_026g.py` | Patch 67: the kill feed's wall, ricochet and pain flags (the arena's block `kill_feed.code`): the kill event's byte +5 from the bullet's pierces and the victim's pools, passed to the hud movie as `penetration_icon`, `ricochet_icon` and `pain_icon`; its check runs the event, the hud's handler and the row from the game's sites on made-up victims, bullets and descriptions, with the game's own part lookup (needs Unicorn) |
| `check_fall_gravity_026g.py` | Patch 72: free fall takes gravity for the step's dt (`FALL_GRAVITY`, two sites rewritten in place in step_down, 0x7E6E6 and 0x7E720): a tick the world steps in parts (each precise input) no longer gives a falling player a whole tick of speed at every part; its check runs step_down's free fall on a made-up controller: whole ticks bit for bit the original's, a tick in 2, 5 or 2 uneven parts one tick of gravity in all (needs Unicorn) |
| `check_step_parts_026g.py` | Patches 166 and 168: patch 166, a part of a tick moves a body at rest (`STEP_PARTS`, one branch of updateAction, 0x7B76B): updateAction and player_step under Unicorn on open ground, whole ticks and moving bodies bit for bit the original's, a body from rest at the sum of its parts' displacements under one cut, a burst's cuts, 50 cuts a second and 1 ms parts, never ahead of whole ticks; a body asked nothing untouched. Patch 168: every part of a walking body made however short, a body from rest at whole ticks' place under every cut, a body creeping under 63 mm/s at rest in parts as in ticks; the speed store kept in a part and written by the step that ends a tick, the registers, stack and x87 stack as the original's. See "A part of a tick moves a body at rest (patch 166)" and "A part of a tick: its least walk and the speed read from it (patch 168)". |
| `rust/patches/src/hit_marker_walls.rs`, `src/hit_marker_walls.toml`, `src/vostok/hit_marker.rs`, `check_hit_marker_walls_026g.py` | Patch 167: no white hit marker for a hit through a wall (`../docs/notes/hit-marker-walls.md`): three lohooks, check_collision once try_pierce let a bullet through (`bullet.pierced`, 0x32D88A: a round through a surface whose material's armor is not 0 is noted by its id; glass, foliage, cloth and paper have 0), player::generate_hit_event's store of the shooter's collector (`damage_collector.hit`, 0x1F3D76: the shooter's mark, walled or clear) and draw_damage_collector once it took its copy (`damage_collector.draw`, 0x238272: no invoke while the collector shows a walled hit); the kill's marker is another call, left as it is; its check runs the three sites in both exes on made-up bullets, players and a hud (needs Unicorn) |
| `rust/patches/src/kill_cross.rs`, `src/kill_cross.toml`, `src/vostok/world_event.rs`, `check_hit_marker_walls_026g.py` | Patch 191: a kill first simulated in a re-simulation keeps its kill marker (`../docs/notes/kill-marker.md`): one lohook (`sites_026g.tsv` `kill_cross.walked`, in on_kill_cross_event 0x233770) lets only a kill (world event type 0) move the kill marker walk's last time (game_world+564h); its check walks event lists as a world load leaves them through the game's walker in the patched exe beside the original (needs Unicorn) |
| `rust/patches/src/kill_feed_once.rs`, `src/kill_feed_once.toml`, `src/vostok/world_event.rs` (`note_life`, `line_death`), `check_kill_feed_once_026g.py` | Patch 281: one kill feed line a death (`../docs/notes/kill-feed-icons.md`, "One line a death"): three lohooks (`sites_026g.tsv` `kill_feed.weapon_icon`, the victim's life written into the kill event; `kill_feed.line`, on_player_killed's start, a death of a place and life already shown leaves through `quiet`; `hud.initialize_match`, a new match shows anew); the hud alone; checked with Unicorn (`tools/check kill-feed-once`) |
| `check_pierce_distance_026g.py` | Patch 173: a bullet's armour penetration does not fall with distance (`PIERCE_DISTANCE`, update_bullet_position's store of the piercing, 0x32F174): update_bullet_position in a level's bounds for five weapon/round floors, damage bit for bit the original's, piercing kept where the original lowers it (needs Unicorn) |
| `check_pierce_walls_026g.py` | Patch 175: every wall costs a bullet something (`PIERCE_WALLS`, try_pierce's k in place, 0x32D99E): try_pierce against static geometry for nine walls by fourteen piercings, the original's k = 1 - (1 - clamp((P - A) / A, 0, 1))^2 and the build's 1 - q^3 (2 - q), q = A / P, damage and piercing x k, the same bullets stopped (needs Unicorn) |
| `rust/patches/src/tick_parts.rs`, `src/tick_parts.toml`, `src/vostok/controller.rs` (`Step`, `IdleTest`, `SpeedMeasure`) | Patch 168: a part of a tick walks, and says a player's speed, as a whole tick does (`../docs/notes/fall_damage.md`, "A part of a tick: its least walk and the speed read from it"): two lohooks, can_skeep_player_step's least walk asked of a part at its tick's worth (`controller.idle_walk`, 0x7C823: a part's walk squared over (dt / 0.05) squared, so no part of a walking body is skipped) and assign_physics_transform's store of m_linear_horizontal_speed skipped unless the step ends a tick (`player.speed_measured`, 0x2D9541: a jump begun in a cut tick reads what an uncut one reads); whole ticks bit for bit; a simulation change (`../docs/notes/client_patch.md` section 3.93); checked by `check_step_parts_026g.py` |
| `rust/patches/src/forward_effects.rs`, `src/forward_effects.toml`, `src/vostok/effect_compile.rs` (`CompileBegin`, `Switches0d`, `send_tile_uv`), `check_forward_effects_026g.py` | Patch 169: the forward effects draw as 0.44a5's (`../docs/notes/client_patch.md` section 3.91): three lohooks in two effect compiles, forward_default's and particle_lighting's pushes for compile_begin (`forward.compile_begin` 0x1D910D, `particle_lighting.compile_begin` 0x1DB34B: the shader configuration's byte 0Dh, CONFIG_USE_OLTA for a DXT1 transparency map, CONFIG_USE_DISPLACEMENT for tiled maps, CONFIG_USE_FUZZINESS for the distortion of the emissive map alone) and forward_default's solid_color_specular, before its constant_tile_uv block (`forward.tile_uv` 0x1D964D: a tiled material's four factors as a float4, which stands: a set_constant keeps a name's first value); stage_lights' constructor and particle pass (`stage_lights.constructed` 0x19015D, `stage_lights.particle_probe` 0x19834B: probe_diffuse_mult registered and set); rendering only; the programs come with content pack forward-effects; its check runs both compiles in both exes on made-up materials (needs Unicorn) |
| `rust/patches/src/parallax_uv.rs`, `src/parallax_uv.toml`, `src/vostok/effect_compile.rs` (`GstageParallax`) | Patch 183: the g-buffer's parallax constants as 0.44a5 sets them (`../docs/notes/client_patch.md` section 3.100): one lohook in effect_gstage_default_materials::compile's parallax block (`gstage.parallax` 0x1DFF85, before t_height_map's set_texture), `parallax_uv_scrolling_factors` and `parallax_uv_scale_factors` from the material's own fields by set_constant<float2> (0x1D9740, a new engine_026g.tsv row); rendering only; the programs come with the London packs |
| `rust/patches/src/freeze_tag.rs`, `src/freeze_tag.toml`, `src/vostok/freeze.rs`, `../crates/srp-validate/src/world/freeze.rs`, `check_freeze_tag_026g.py` | Patch 160: Freeze Tag, mode 12 (`../docs/notes/freeze-tag.md`): a lethal hit freezes, a teammate thaws in 4 s within 2 m, a body by itself after 120 s, a team's last one fighting on the other's maps 15 s after his team was down to him (`minimap.enemy_spotted`, order 3; the hud told `root.freeze_tag_revealed` and the reveal `root.freeze_tag_reveal`, which it pops up for a few seconds), first to five rounds; the rule saved after the respawn rule's (version 4, 201 bytes; the game reads it by its version byte); `respawn.tick` (order 0, Artifact Hunt's 1) and `carry.input` (order 0, patch 78's 1, exit `held`) shared, each handler acting in its own mode. Unicorn: `tools/check freeze-native`. Not run in a game. |
| `rust/patches/src/artefact_carry.rs`, `check_artefact_carry_026g.py` | Patch 78: H (the game's unused action `artefact`, default H, a controls row) + an artefact quick key lowers the weapon and raises the artefact above the right palm in both views; switching lowers the old item before raising the new one. Use takes an offered or death-dropped artefact into a free container, with the existing collection UI. Deterministic input/snapshots, native inventory ownership, model callbacks and matching damage poses. See [controls, architecture and validation](../docs/notes/held_artefact_transfer.md). |
| `rust/patches/src/bake_cache.rs`, `src/bake_cache.toml`, `src/vostok/baker.rs`, `src/vostok/files.rs`, `src/vostok/crc32.rs`, `check_bake_cache_026g.py` | Patch 70: the baked camouflage and decal textures kept from game to game (the folder deleted only for another revision, its files back in the baker's list) and baked or loaded once while asked for again: seven `lohook`s (`sites_026g.tsv` bake.* and crc32.step); its check runs game::game's delete, the game's own check_loaded, translate_query's look-up, the texture made by a bake and a load, and finish_query on a made-up baker, folder and queries (needs Unicorn) |
| `rust/patches/src/bake_async.rs`, `src/bake_async.toml`, `src/vostok/bake_gpu.rs`, `check_bake_async_026g.py` | Patch 121: the camouflage/decal bake does not wait for the GPU: level 0 a GPU copy of the target, the compressed levels copied to stagings and flushed, at most 8 bakes on the GPU (with all 8 taken, the oldest completed on the spot for the next), polled each dispatch with the no-wait map, the DDS allocated only then, and process_compression's own tail run, on a 6 ms budget a frame; nothing is put off or asked again; the save owns the MT DDS (no copy), at most 64 saves and 128 MB not written yet; nine `lohook`s (`sites_026g.tsv` bake.issue, bake.resume, bake.save, bake.free, save.freed, compress_mip.readback, resources.dispatched, engine.tick, game.exit_start); its check runs them in Unicorn on a made-up D3D11 context |
| `check_research_026g.py`, `../crates/research-rule/src/tests.rs` | Checks of patch 53: the first runs the built exe's hooks, the cook (with the game's own register_cook, rule constructor and config look-ups) and the rule's slots on made-up games, worlds and huds (needs Unicorn); the second the rules as Rust unit tests |
| `check_artefact_hunt_026g.py`, `../crates/artefact-hunt-rule/src/tests.rs` | Checks of patch 171 (Artifact Hunt): the first runs the built exe's cook (the game's register_cook, rule constructor and config look-ups), the rule's slots through the game's own callers (a carrier's leave through the roster loop 0x2D2180, its place dword the game's), the tick, the respawn rule's two sites, the input entry, can_sprint and apply_modifier, the artefact's query and scene, the glow, the icon's mark and the announcer on made-up games and worlds (needs Unicorn); the second the rules, the wire and the use key's reach as Rust unit tests |
| `check_weapon_camo_026g.py` | Runs the original's and patch 44's 0x24B0D2 of weapon_cook::on_weapon_subresources_ready on made-up weapon configs and models, with the game's parameters constructor, string assign, release and boost invoker, and each bake's callback (needs Unicorn) |
| `check_kit_change_026g.py` | Runs the original and patch 31's respawn rule tick, with the places' tick and the game's own spawn, the view of a kit change, the hud's update of the local player, mouse moves and the mouse's buttons through the game world's input handler and the warmup mode's step on made-up objects (needs Unicorn) |
| `check_death_camera_026g.py` | Runs the original's and patch 46's mouse moves through the game world's input handler (the death screen, a live player, spectators, a death before the start) and update_camera's call of the view's update on a made-up eye transform (needs Unicorn) |
| `check_baked_texture_026g.py` | Runs the original's and patch 35's baked-texture list of the camouflage/decal baker (the look-up, the push and check_loaded_baked_texture) on made-up loads, among them those of the crash of 2026-10-17 (needs Unicorn) |
| `weapon_preview_026g.asm`, `weapon_preview_026g.section.bin` | The source of patch 32's code (a weapon's upgrade window shows the weapon) and that code assembled for 0x2E50 of `.srp`, its state at 0xE00 of `.srpd`, `-DFIND` the stash code's address and `-DCAMERA` patch 45's camera (weapon_table_026g.asm), which `patch_026g.py` reads. Assembling the source again gives the same bytes |
| `weapon_stash_026g.asm`, `weapon_stash_026g.section.bin`, `check_weapon_stash_026g.py` | Patch 32's find_kit grown: a weapon no kit holds is shown in the chosen kit's hands from a scratch copy of the account's profile; assembled for 0x360 of `.srpw`; its check runs it with the game's own profile and record copies (needs Unicorn) |
| `weapon_table_026g.asm`, `weapon_table_026g.section.bin`, `check_weapon_table_026g.py` | Patch 45: a weapon's upgrade window shows the weapon in the air above the lobby's workbench (the spot and the view from the lobby project's `srp_lobby`), turning about its middle, the camera flown there once it is, and a drag (the left button too, off the movie) turning it; assembled for 0x6B0 of `.srpw` (0x800 until round 5d), its state at 0xF00 of `.srpd`; its check runs the lobby's handlers, the camera's constructor and tick, its drag buttons and mt_draw's two sites with the game's own code (needs Unicorn) |
| `weapon_decals_026g.asm`, `weapon_decals_026g.section.bin`, `check_weapon_decals_026g.py` | Patch 47: a weapon wears a decal (the bake patch 44 asks for paints it; the code takes two, the server gives one slot) and the lobby's decal editor places them on the weapon above the workbench; on armour too, the editor starts only on a decal its item holds and its preview reads only a `data/decals` entry there is; assembled for 0x1200 of `.srpw` (after patch 45's code; 0x1000 until patch 45's round 6), its state at 0xFC0 of `.srpd`; its check runs the bake with the game's own unpacking, the editor's sites with the game's own encode and the preview's textures' guard (needs Unicorn) |
| `upgrade_preview_026g.asm`, `upgrade_preview_026g.section.bin`, `check_upgrade_preview_026g.py` | Patch 48: an upgrade dropped on a weapon in its upgrade window is shown at once (the character made again from patch 32's scratch with the change, before the request leaves), the server's account staying the truth; on_player_ready logs the time the lobby character's player took; assembled for 0x2000 of `.srpw` (its third page), its state at 0xD60 of `.srpd`; its check runs the six sites with the game's own setup_profile, profile copy and config lookups (needs Unicorn) |
| `weapon_draw_026g.asm`, `weapon_draw_026g.section.bin` | The source of patch 32's draw (a weapon's window draws the player as the lobby does) and that code assembled for 0xD20 of `.srp`, which `patch_026g.py` reads. Assembling the source again gives the same bytes |
| `check_weapon_preview_026g.py` | Runs the original's and patch 32's upgrade window start and close (with the lobby camera's own setter), `setup_profile`'s entry, the lobby camera's three distance clamps and the player's decal pose on a made-up lobby, loaded as is and rebased (needs Unicorn) |
| `check_forward_scroll_026g.py` | Runs the original's and the build's forward-effect compile, with patch 28's two hooks, on made-up materials and compares what each sends; runs the third hook against the game's own binding of `scene_time`; loaded as is and rebased (needs Unicorn). |
| `selftest_026g.py` | Builds every variant and checks the general rules on each from what the build records and the patches declare (no byte changed undeclared, no relocation or branch into a rewritten byte, every hooked function's ABI, every branch target known, the PE, the .bin files current), and each patch's own code where it guards its ABI; needs the original exe, nasm (2.16), gcc (`-m32`), GNU ld and Python unicorn. `release/release.sh` runs it before a release (step 2, its Linux part): not during development |
| `survarium_login_server.crt` | The login certificate (the same file as `srp-021d/certs/survarium_login_server.crt`) |
| `launcher/` | The game's launcher made to work again, and to keep these files current: its patch tool, the one piece of new code, the self-test and its own README. Its updater is `../../client/updater` |

## The arena (`.srpx`, `.srpxd`) and call shapes

Two things keep a new exe patch from the mistakes PR #297 shipped
(`docs/notes/client_patch.md` sections 0.3 and 0.4).

**`.srpx` and `.srpxd`, the arena.** The exe's section table holds twelve
entries (it is at file 0x210 and the headers end at 0x400); the game's seven
plus `.srp`, `.srpd` and `.srpc` take ten (`.srpc` is the death camera's
page and then `.srpw`'s three, the weapon camouflage's: one code section
since 2026-12). The last two are a growing arena, so a later patch need not
add a section of its own: `.srpx`, its code (read and execute), and from
the next page `.srpxd`, its data and state (read and write). **No section
of the exe is both writable and executable**: `build()` stops on one
(`refuse_writable_code`). So whatever is written at run time, by a patch or
by the game into an object a patch hands it (a console variable, a list
node, a type descriptor's name cache), is a data or state block's, never a
constant of a code block, where a write is an access violation
(client_patch.md 0.3; `section_guard_026g.py` runs a Unicorn check with the
sections' protections watched). **A patch is plain C or NASM, and the
tooling links it** (`link_026g.py`): it declares its blocks in
`patch_026g.py`'s `ARENA`, an `ArenaBlock(name, kind, align, sources)` each
(`kind` "code", "data" or "state"; `sources` its `.c` and `.asm` files);
every source becomes an ELF32 object (`nasm -f elf32`, `gcc -m32 -c` with
Research's flags) and GNU ld links them all at `.srpx`'s VA, one output
section per block: the code blocks in `ARENA`'s order, then from the next
page the data and state blocks in `ARENA`'s order (a code block takes its
sources' `.text` and `.rodata`, a data block `.data`, a state block `.bss`).
Sizes and VAs are what the link gives: nothing is reserved or pinned, and
two PRs adding blocks do not collide. Calls between patches are by symbol
(the engine library's `engine_...`, below); the game's addresses stay
absolute (the exe is never rebased); a hook site takes its target from the
link by symbol (`RESEARCH_HOOKS`, `ARTEFACTS_HOOKS`: site, bytes, symbol,
opcode). The link refuses, loudly, a missing tool, NASM other than 2.16
(NASM 3 assembles `jmp near` to a label as a short jump), a section no
block takes, a relocation other than R_386_32/R_386_PC32, an undefined or
doubly defined symbol and an arena past `ARENA_LIMIT`.

No prebuilt arena code and no generated source is checked in: every build
(the self-test's, the release's: `release/build-zip` builds in the dev shell)
writes the generated sources and links from source. A release records the
arena's SHA-256 and stops when the exe's is not the one its self-test linked.

**A Rust crate as a source** (the framework: `../docs/notes/rust_patches.md`):
a block may name a crate's `Cargo.toml` (its name, its `[lib]` path and the
crates it names by `path`; nothing else of it is read). The link builds it
with the dev shell's nightly **rustc alone, offline** (no cargo:
`-Zbuild-std` resolves the standard library's whole workspace and needs
crates.io): `core` from the toolchain's rust-src and an empty
`compiler_builtins`, once a toolchain, into `~/.cache/skhid-arena/
sysroot-<key>` (every worktree's; `SRP_ARENA_CACHE` names another folder, and
`SRP_ARENA_CACHE=off` builds into `srp-026g/target-arena/` and keeps
nothing); then the path crates as rlibs and the crate as a staticlib,
all for `i686-unknown-linux-gnu` with `-C relocation-model=static -C
target-cpu=pentium4 -C opt-level=s -C panic=abort -C codegen-units=1`, fat
LTO, no debug information, paths remapped. It takes the crate's one object
out of the archive (a symbol it would need from `compiler_builtins` is an
undefined symbol, which the link refuses) and checks it as any other
object. Its build's files (the crate, the crates it names by path, what it
`include!`s) are the source's digest. What rustc made of each crate is kept in
that folder by what it was made from (the compiler, its flags, the bytes of
the crates it links, and every file and environment variable its dep-info
names), so a build that changes no Rust source compiles none (4 s instead of
28 s) and a new worktree starts from the last build of any other; an output
no build took for 30 days is deleted. The release and the self-test build
with `SRP_ARENA_CACHE=off`: from source, as before. `python link_026g.py` prints the
rustc version with the others.

**Adding a block:** one `ARENA` row and its source file; `global` the labels
a hook jumps to, `extern` what it uses of other patches; its hooks as
(site, bytes, symbol, opcode) rows made in `build()`; each declared in
`INSTALLS` (below). A Rust patch:
`../docs/notes/rust_patches.md`. The arena's blocks today (`python
link_026g.py --sizes` prints their bytes, pages and languages):

| Block | Patch | Language |
|---|---|---|
| `research.code`, `research.data`, `research.state` | 53, Research (the cook's type descriptor; its state `rn_state`) | NASM, Rust |
| `artefacts.code` | 54, the artefacts | NASM |
| `engine.code` | the engine-function library | NASM (generated) |
| `match_keys.code`, `match_keys.state` | 58, the kit keys and the match chat option | NASM |
| `hide_ui.code`, `hide_ui.data` | 62, the key that hides the interface | NASM |
| `kill_feed.code` | 67, the kill feed's flags | NASM |
| `patches.code` | the Rust exe patches, one crate (the framework's example is 34, the commit_suicide key) | Rust, generated hook entries |

The older fixed sections stay as they are (client_patch.md 0.3 says what
moving one would take).

**Call shapes.** Every function a patch installs — a vtable slot, a delegate,
a callback, a hook the game enters — declares in `patch_026g.py` the game's
own function it stands in for (its model) or an explicit ABI (`INSTALLS`,
`CALLBACKS`, `INSTALLED_VTABLES`). `build()` refuses an install it does not
name (a call, jump or pointer into our code at any offset of any write), and
a `*_vtable` of the arena's C code without a model (`audit_vtables`). The
self-test (`test_call_shapes`) reads what ours pops from the built bytes
(every `ret` reachable) and the model's from the original exe,
`tools/re-kit/v026g/abi.tsv` having to agree where it has the row, and fails
on a mismatch for: every SLOT, ENTRY (the model is the function at the site),
CALLEE (the replaced call's target, less the pushes replaced with it) and ABI
site (its declared pops); every CALLBACK; every slot of ours of every
INSTALLED_VTABLES vtable (Research's rule, cook and link resolver: check 53's
comparison, now the rule for every patch). It also flags an INSTALLS row no
built variant installs. A negative test rejects a rule vtable slot 16 that
pops 4 where tdm's pops 8 (Research's first `rn_deserialize`).
**Driven through the game's caller.** A `ret` comparison cannot see the
order of the arguments (Research's slot 7 took `(type, time, data)` where the
game passes `(type, data, time)`: #297's review). So each slot of ours of each
INSTALLED_VTABLES vtable, and each CALLBACK, names a case of its patch's
Unicorn check that reaches it through the game's own caller (the loop or
dispatcher that calls it in the game, with what the game passes there): the
self-test fails a slot or callback with none, or a case its script does not
have, and a negative test shows both refused. **Not checked here:** INLINE sites (a call of ours over other instructions) and
JUMP sites (a jump into ours from the game's code), which are declared but
left to each patch's own Unicorn check.

### Calling the game's functions: the engine-function library

The game's compiler (LTO) gave many of its functions arguments in any
register, some in registers and some on the stack, and either side cleaning
up. A patch does not call them by hand: it calls the library's function,
an ordinary cdecl one, and the library's thunk puts each argument where the
game's function takes it (`docs/notes/client_patch.md` 0.5).

- **From C:** `#include "engine_026g.h"` and call it:
  `const struct engine_cfg *mode = engine_cfg_child(root, "mode");`. The
  link gives each call its address; no inline asm. (Research's C does
  this for the eleven game functions it calls; GetCurrentThreadId, a
  Windows import, it calls through its import slot as before.)
- **From NASM** (a block of the arena): `%include "engine_026g.inc"` (an
  `extern` each), push the arguments right to
  left, `call engine_...`, `add esp, 4 x their count`. EBX, ESI, EDI and EBP
  are kept; EAX, ECX and EDX are not. The result is in EAX (a byte result
  widened), EDX:EAX for 64 bits, ST0 for a float.
- **A function the library lacks:** add a row to `engine_026g.tsv` with
  its C name, VA, where each
  parameter goes with a word of the re-kit's role there (`EAX:table
  EDI:key`, `ESI:allocator EAX:size ESP+4:description`; `-` for none) and
  its C prototype. Its re-kit rows (`tools/re-kit/v026g/abi_inputs.tsv`, `abi.tsv`)
  must have every argument and the cleanup (`ret_cleanup`) and, if it
  returns something, the result; append the rows that are missing (from the
  function's body and its callers; the re-kit's README). The next build
  generates its declarations. The generator refuses a
  row whose locations are not the re-kit's, a parameter whose word is not in
  its location's role (two parameters swapped: the words do not fit), a
  stack slot missing, a cleanup that is no number or larger than the slots, a
  result the rows do not give, and what
  it cannot pass (an XMM argument, varargs).
- **A virtual function** (the game calls it through its object's vtable,
  `mov eax,[ecx] / call [eax+slot]`, and the object's class varies): its row's
  `call` is `virtual` and its `va` is `<class>+<slot>`, the class whose
  virtual it is and the slot's byte offset
  (`survarium::pure_game_effect_emitter+0x20`). Its implementations are the
  re-kit's `vtables.tsv` rows of that slot whose class is the class or one
  derived from it (`base`): each vtable, the function its slot holds there.
  Each implementation must have its rows, all the same and thiscall (`this`
  in ECX, the stack slots popped), and the row's words are checked against
  each. The thunk takes `this` as its first argument and calls the slot of
  its vtable. A class found later is one more `vtables.tsv` row (and its
  function's ABI rows); a slot of a class with none is refused.
- **The check** (`check_engine_026g.py`, in the self-test): for every
  function, what the exe's `ret`s pop is abi.tsv's cleanup; the thunk, called
  with a marker per argument, reaches the real function once with each marker
  in its register or slot, and comes back with the stack balanced, EBX ESI
  EDI EBP kept and the result where C takes it; the config's look-ups, the
  field writers, the statistics' listener, the pool lookup and the
  allocation's name run for real on made-up data. **Caught:** a spec row
  with parameters swapped or out of order (the generator), a wrong cleanup
  in abi.tsv (the exe's `ret`s), a thunk that does not follow its rows, and
  a wrong re-kit location for the functions run for real; negative cases
  show each. **Not caught by the self-test:** a re-kit row whose location is
  itself wrong, role and all, for a function not run for real (the thunk and
  the check both follow it). Research's other functions (malloc, the rule
  base's constructor, the message, Invoke, register_cook) run for real in
  `check_research_026g.py`; a patch's own Unicorn check covers the
  functions it calls.

## How to apply

### The late join (patch 11, patch revision 5)

A player who presses Play goes into a match that is being played, if one
takes players. It is part of the default build since revision 5;
`patch_026g.py --no-late-join` and every `--cave=hash-mismatch` build are
without it and say revision 4.

What the game does differently, from its first connection to a match:

- it keeps twenty histories and twenty statistics records whatever the
  roster, and its input masks (0xED, 0xEE) have three bytes;
- it says so in its match connection: 0xD8's debug byte is `80` (`81` with
  `-debug_hash_mismatch`), where a game without the patch sends `00` or `FF`;
- each roster place has its own ranges of callback and weapon ids, so a
  place added later does not move the ids of the others; animation ids are
  appended in roster and kit order;
- on the server's 0xE4 during play it checks the newcomer's profile, loads
  its kits in the background, installs the player without making it enter,
  and answers (0xE0 with a marker no snapshot upload can have) "installed",
  "failed" or "busy". The profile stays allocated until its players are
  destroyed.

The server waits for every game's "installed", then gives the newcomer a
fresh world and the inputs since, checks that it computes the same, and
lets it enter at a tick all are told. The players already in the match keep
their clocks and histories. A join that fails frees the newcomer's place in
the lobby, keeps its roster place taken, and closes that match to later
joins.

**A game with this patch and one without never play one match**: the worlds
they keep differ. The server tells them apart by the patch revision (5 or
later) and has a queue for each (`docs/notes/matchmaking.md` section 9).

Build the code and check it (nasm, a C compiler for x86 and GNU ld; `CC` and
`LD` name others than `cc` and `ld`):

```sh
python late_join_026g.py --write-bin          # late_join_026g.section.bin and .json
python late_join_026g.py --check-bin          # are they what the sources give here?
python check_late_join_026g.py /path/to/survarium.exe --nasm /path/to/nasm
cc -std=c11 -g -O1 -Wall -Wextra -Werror -pthread -fsanitize=address,undefined \
  late_join_runtime_026g.c test_late_join_runtime_026g.c -o /tmp/srp-late-runtime-test
/tmp/srp-late-runtime-test
```

`patch_026g.py` and `selftest_026g.py` need none of that: they read the
checked-in `.bin`. The self-test (check 15) assembles the 4096 bytes of
assembly again and compares, and checks the build with the late join
against the build without it.

The machine-code checks need Unicorn 2.1.4. They cover native profile
decoding, the query and callback conventions, slot and weapon binding,
animation indexing, preparation, acknowledgement and cleanup, the fixed
capacities, where a slot's grenades and traps are among the saved objects
(patch 14) and the PE file. Resource scheduling, physics, animation and UI
set-up, transport and player destruction are intercepted there. The C tests
cover cancellation, retries, failed loads and concurrent destruction, and
count allocations and references (where AddressSanitizer loops at start,
run the test with `setarch -R`). Neither shows that games agree in a match.

Server tests cover preparation retries, packet loss, stale
acknowledgements, failed catch-up, reconnects, departures, living, dead and
respawned players in the snapshot, the match's end, Team Deathmatch
tickets, duplicate seats, squads entering together, the two queues, session
persistence and growth to twenty players, and a test through the whole
stack covers login, the lobby, catch-up, entry, input relay and results:

```sh
cargo test --locked -p session -p login-server -p lobby-server -p udp-transport -p survarium -p match-server --lib
cargo test --locked -p srp --test v026g_end_to_end
```

**What was run in the game, and what was not** (2026-10-13). The author of
the code ran the exe built by hand before it had a revision (it signed in
as revision `0x80`, with the code 0xE5C bytes lower in the section): joins
of two games into three and four on map 61, a battery mode, with the
starter kit and with other equipment, in step from 53.4 s to 133.3 s with
no resync. The revision 5 exe has the same code at another address; its
build passes the self-test, the machine-code checks and the C tests
(2026-10-14). **Run with the revision 5 exe (2026-10-13, the test server): a match of two games, in step. Not run with it: a join that completes** (the one tried was given up by the server because the games stood on one PC and only the one in front played: patch 12). Never run with either: a join into a Team
Deathmatch, a fight, a death and a respawn after a join, a change of kit,
a roster over four, a match that nobody joins played to its end.

`late_join_026g.py ORIGINAL OUTPUT --test-session 0x1000` builds an exe for
tests only, which passes the login by and connects straight to its
`-server=host:port` as that session. Use a session for each game with the
`late_join_native` example of the match server; for six players at the
start: `cargo run -p match-server --example late_join_native -- 2249 61 starter 6`.
Sessions start at `0x1000`; `join` on its input reserves each further
player.

### Released patch

```
python patch_026g.py <game>/binaries/x86/survarium.exe <game>/binaries/x86/survarium_skhid.exe
    (add --no-late-join for the revision 4 exe, for a server that does not ask for 5)
copy survarium_login_server.crt <game>/resources/ssl/survarium_login_server.crt
```

The source exe is never changed; the output must be another file. Then start
the game **from `game\binaries\x86`** (it finds the certificate by a path
relative to where it is started):

```
survarium_skhid.exe -localization=english -server=<host>:<login port> -minimum_resources_memory_size=768
```

Or let `make_client_026g.py` do all of it, without touching the game folder.
`bugtrap.dll` and `updater_skhid.exe` build reproducibly: the same commit,
toolchain and `SKHID_REVISION` (the release revision their version resource
says; `release/build-zip` sets it) give the same files in any folder, so a release builds them afresh
instead of copying the last download's (`../../client/check-reproducible.sh`
checks it; the downloads listed above were made with `--bugtrap=` naming a
kept DLL). First build the crash reporter with `../../client/bugtrap/build.sh`,
then:

```
python make_client_026g.py <game folder> <new folder> --server=<host>:<port> [--localization=ukrainian] [--check]
python make_client_026g.py <game folder> <new file.zip> --pack-zip --server=<host>:<port> [--localization=ukrainian] [--check]
```

It writes `game/binaries/x86/survarium_skhid.exe`,
`game/binaries/x86/bugtrap.dll` (the Rust crash reporter),
`game/binaries/x86/play_skhid.bat` and `play_skhid.sh` (Windows and Linux launchers),
`game/resources/ssl/survarium_login_server.crt` and
`README.txt` and `LINUX.txt` into the new folder, or a ZIP with `--pack-zip`, to be copied over
the game. With `--no-launcher` these are
the only seven files shipped; source, symbols, tests and development tools are
excluded.

Without that option it adds the launcher (`launcher/README.md`), made from the
game folder's own `survarium_launcher.exe`: `game/binaries/x86/launcher_skhid.exe`,
`updater_skhid.exe` (build it first with `../../client/updater/build.sh`, or pass
`--updater=<path>`), `7zr.exe` (7-Zip's standalone extractor, the copy of
`../../client/updater/extractor/`: the updater unpacks the original game with it when
a player has none; `--extractor=<path>` names another copy, which must be the same file),
`updater_skhid.url`, the ten pages of
`game/binaries/x86/launcher_skhid/`, and `Skhid.bat` and `Skhid.sh` at the top, beside `game/`
(`Skhid.sh` is the file of that name here: on Linux, `bash Skhid.sh` in the game's folder runs
`play_skhid.sh` from there).
`--site=https://<host>` names the server's web
page when it is not `https://<host of --server>`. A player then unpacks the ZIP into
the game's folder (the one that holds `game`) once and double-clicks `Skhid.bat`,
which starts `launcher_skhid.exe`: it looks for a newer ZIP on that site, installs it, brings the
game's patches to the server's `/patches` list, and enables its PLAY button only for a game the
server lets in (`launcher/README.md`, "How an update works"); PLAY starts the game in the
language chosen in it. The same input gives the
same ZIP byte for byte, which the updater relies on. Back up the original `bugtrap.dll` and login certificate before
installing. `--check` does every check and writes nothing. Existing ZIPs are
never overwritten. `--bugtrap=<path>` selects another built DLL; by default
the builder reads `client/bugtrap/target/i686-pc-windows-msvc/release/BugTrap.dll`.

Game content no longer goes into the ZIP: it ships as `resources.db.patch_<n>`
files that the updater fetches from the server's `/patches` list
(`../../client/updater/README.md`, "Patches"). The region options of
earlier releases (`--resource-region`, `--resource-grow`, `--resources-out`)
are gone, and so is the updater's one-time restore of the regions an
earlier release changed in place ("What earlier updaters left" there).

Full overlays embed the supplied `--server` address in the executable, so
players do not need `-server=` at launch. The generated batch file retains
the language and allocator options. To use another server, add
`-server=host:port` to its start command. Login supplies the lobby address;
the lobby supplies the match address. Neither needs embedding.

For the standalone patcher, add `--server=host:port` at patch time to embed
the default. Without that option it retains the original address behavior.
An embedded hostname is limited to 63 ASCII bytes and the port to 1–65535.
`--cert-only` does not support embedding; cert-only overlays still pass the
address through their batch file.

On Linux, use **Wine 11.0+ with modern WoW64** (tested: **11.8 Staging WoW64**)
and Winetricks. Run `bash play_skhid.sh` from `game/binaries/x86`.
See [LINUX.txt](LINUX.txt) for setup and troubleshooting.

`bash play_skhid.sh launcher` starts `launcher_skhid.exe` in the same Wine
prefix instead of the game (not run under Wine by us yet).

The launcher is executable in folder output and has Unix executable permissions
in ZIP metadata. Launcher and packaging tests use synthetic fixtures and mocked
Wine commands, without game files or downloads:

```
python -m unittest discover -s . -p 'test_*.py'
bash -n play_skhid.sh
```

Other builds of the patch: `--cert-only` (only patch 1), `--cave=hash-mismatch`
(patch 4 in another place, see below), `--check`.

## Login menu account hint

The login movie's old registration button is replaced with plain text (released in
`resources.db.patch_12`; its source is `../flash/login_menu`, srp's class `SrpLoginHint`):

- English: "Account created on first sign-in"
- Ukrainian: "Акаунт створюється під час першого входу"
- Russian: "Аккаунт создаётся при первом входе"
- German: "Konto wird beim ersten Login erstellt"
- Polish: "Konto powstaje przy pierwszym logowaniu"

The hint wraps inside the login panel. The old button is hidden and disabled,
removed from keyboard focus, and its browser callback is erased. All five game
languages have a translation. The language comes from the native client's
localization data, so it follows `-localization`.

The released movie keeps its archive entry's size and CRC (zero padding and
four trailer bytes), so the signed file table stays intact. A change of it is
an edit of `../flash/login_menu/src`, built like any movie of the trees
(`tools/actionscript/flash_tree.py build`, [lobby-source.md](../docs/notes/lobby-source.md)).
The bytecode builder that made it (`login_hint_026g.py`) is in git history only.

## Field-of-view slider

Settings → Gameplay, a group of the right column under the HUD group: its heading "World FOV:" in the headings' look (`st_srp_world_fov_option`, the world's field of view beside patch 219's weapon view under it; `st_fov_option` until then, with the colon
gamma has, as "Friends:" and "HUD:" are), the stock slider under it, 50 to 100 (`../flash/main_menu/src/SrpFieldOfView.as`; 2026-11-06, the owner: "we can move fov
to game maybe?", for the Graphics tab's Vulkan options' button). Exe patch 83 keeps it: `uro_fov` in the
Settings' call answers `root.srp_slider_option(name, label, degrees, least, most)` and sets whole degrees
within uro_fov's range, user.cfg at once (`rust/patches/src/hud_options.rs`, `vostok::settings::FieldOfView`).
The game's own video option 7 (a "FOV" slider) names "fov" again, no variable's, and the movie binds nothing to it:
one owner of uro_fov in the menu (a video option bound to it would write, at every Apply of the Graphics tab,
the value it read when the window opened). Until then the slider was the Graphics tab's, under gamma,
the game's option 7 bound to it (patch 22 named uro_fov there).

The slider waits for patch 83's answer: with an exe without it, it does not show. A change of it is an edit
of `../flash/main_menu/src` (`tools/actionscript/flash_tree.py build`). The Graphics tab's slider (from
revision 11, `fov_slider_026g.py`'s, in git history only) was checked live in the lobby and in a match;
the Gameplay one in Ruffle only (`../scripts/hud-options/check.sh`) and patch 83's side in Unicorn
(`check_hud_options_026g.py`).

## Silver only: no gold, no exchange

Gold is gone (the owner, 2026-11-08): silver is the one currency. The lobby
movie has no gold balance, no exchange window (`MessageMoneyExchange` and its
stepper were removed; the two symbols the graphics bind keep empty classes)
and no "Get Gold": every price is silver, a premium item's too
(`docs/notes/buy-gold.md`, `docs/notes/exchange.md`). The windows that offered
gold (the skills reset, the reroll, the upgrade, the repair, the rename, the
premium shop) offer silver only. The exe is not changed; the server answers
`47 04` as a request it does not know. The exchange's history (revisions 23 to
53: both ways at 100 silver a gold, Get Gold opening it) is in git.

## Buy for modified items

`InventoryList.showContextMenu` and `LobbyMenu.try_buy_item` (in
`../flash/lobby_menu/src`): right-click on an owned item with modifications lists Buy, which buys a stock one (the rules: `docs/notes/buy-modified.md`). The
menu (`InventoryList.showContextMenu`) listed Buy for an item that is not a
stack only when `!itemData.rank`; an owned item's rank is its number of
modifications (the server's `roll_modifications`), and a dictionary item's
is its rarity. The test becomes `!rank || itemAvailable`, the method's own
"owned and enabled" (`descriptor <= 100 && enabled`). Shop, bundle and bundle-content entries are never `itemAvailable`, so
they keep the old rule. `buyElement` and `try_buy_item` go by the dictionary
id and the shop's
price and seller, so nothing else changes; the server gives a new item
without modifications.

From revision 25 to 2026-11-01 a buy on an owned item was not asked "This
item is already purchased by you. Would you like to buy anyway?":
`LobbyMenu.try_buy_item`, which every buy goes through, asked it only for a
buy from the shop's list (`sourceSlot == 200`), not from an owned item's own
slot (100 or less). From 2026-11-01 it asked for every buy but a bundle's
(`sourceSlot != 300`), camouflages included, except the right-click menu's Buy
on an owned item. Since 2026-11-05 (the owner: buying through the upgrade
window or from the inventory should not ask) every caller says where the buy
was started (`try_buy_item`'s `origin`, a `BuyOrigin`: `SHOP`, `OWN`,
`UPGRADE`) and only a buy started in the shop asks, camouflages included, a
bundle never (`docs/notes/items.md` §6).

## The craft window: Buy and Sell, Continue and Exit

`InventoryList` and `MessageCraftItem` (`../flash/lobby_menu/src/survarium`): right-click on an item in
the craft window's list ("Upgrade") gives Buy and Sell only, and its result offers Continue and Exit (the
rules: `docs/notes/craft-menu.md`). The window locks the inventory list (`lockControls(true)`), and
`InventoryList.showContextMenu` ended at once on a locked list. While a `MessageCraftItem` is on the
lobby (`findCraftWindow`; or an `UpgradeWindow`, `findUpgradeWindow`) it now calls
`showWindowMenu(activeItem, craft, upgrade)` first, whatever the lock, which shows the window's menu
(Buy by the list's rule; Sell for an owned item, not the item being upgraded or the donor the window
holds, `MessageCraftItem.holds`); otherwise a locked list has no menu, as before. Buy goes as the
item card's (`buyFromCraftMenu`: the dictionary id, the shop's price, the shop's seller); Sell
through the list's `sellItem`.

After an upgrade the window's result had one button, Ready, which closed it.
`MessageCraftItem.fillCraftedItem` now ends with `offerContinue()` (but for a refused craft): the window's Cancel shows again as Exit (the lobby already closes
the window on it, as on Ready), and the Ready button becomes Continue, side
by side. Continue closes the window as Exit does, puts the main item (as the
inventory has it now) on the item card (`setPrimaryItem`) and sends the
list's `craft_item` event, which opens the Upgrade window for it again with
an empty donor slot; an item with three modifications, or not craftable,
just closes. The words are the game's: `btn_exit_label` and
`btn_go_to_online_store` ("Continue"). Not in a release yet.

While the window is open, hovering an item of its list compares it with the item being upgraded
(`MessageCraftItem.compareWith`), not the equipped one; with no item being upgraded, no compare
card (`LobbyMenu.showItemHint`). Not in a release yet.

## Weapon scope context menu

`InventoryList` (`../flash/lobby_menu/src/survarium/controls/InventoryList.as`: `isUpgradeable`,
`upgradeLabelKey`) adds the existing localized **Optics** action to a compatible weapon's right-click menu, in the inventory or an equipped slot. It
opens the scope editor already shipped in revision 19. Armor still opens its
camouflage/decal editor. See [weapon_scopes.md §5](../docs/notes/weapon_scopes.md#5-weapon-right-click-menu).
This does not change the executable or reserve a release revision.

## Building the lobby movie (from source)

The lobby movie is one file (`flash_movies/lobby_menu.swf`), and a patch that
carries it replaces the players' movie whole. It is built one way only, from
its ActionScript source tree, `../flash/lobby_menu/src`
([lobby-source.md](../docs/notes/lobby-source.md)), with every lobby change as
an edit of it:

- the features written in the game's own classes: silver only (no gold, no
  exchange: the windows that offered gold, `StatusPanel`, `PlayerInfo`), Buy on owned items in `LobbyMenu` and
  `InventoryList` (#215), the craft window's Buy/Sell and Continue in
  `InventoryList` and `MessageCraftItem` (#216), Optics in `InventoryList`
  (#217), the player gear in `LobbyMenu` and `PlayerRanking` (#232);
- the rooms window, new UI, in `../flash/lobby_menu/src/survarium/rooms`, and
  its parts in `TopMenu`, `StatusPanel`, `LobbyMenu`, `BottomPanel` and
  `PlayerRanking`.

```sh
python build_lobby_026g.py <patch_24's lobby_menu.swf> <new lobby_menu.swf>
```

It needs `private/actionscript/tools.json` at the repository root (a JDK and
Apache Flex 4.16.1: `tools/actionscript/README.md`; `--tools` names another).
One Flex run compiles the whole tree, and its code goes into revision 24's
movie in place of all of its code; the graphics, fonts and symbol bindings are
revision 24's. About 5 seconds; the same tree gives the same bytes. Nothing is
patched in bytecode; the steps that did (`rooms_026g.py` to
`player_gear_026g.py` and their Java patchers, on revision 23's movie) are in
git history only.

Tests: `python -m unittest test_build_lobby`. Not in a release yet.

## What each patch does

Addresses are virtual addresses in the original exe. The evidence for each
is in `../docs/notes/client_patch.md`. Every site is compared with the
original bytes first, so another build or an already patched file is refused.

### 1. The code-signing certificate check (needed to start at all)

- **Where:** the function at 0x12A10 becomes `xor eax,eax; ret`.
- **Why:** at start the client takes the survarium.com certificate from its
  own Authenticode signature, asks Windows whether its chain is valid now,
  and only then verifies the signature of the `resources.db` file table with
  that key. The certificate ran out on 2015-06-06, so every unpatched 0.26g
  client stops with "Resources archive is corrupted".
- **What stays:** only the chain check is skipped. The file table's
  signature was still verified until revision 12, which skips that too
  (patch 24).

### 2. The single-instance check

- **Where:** `jz` at 0x124F9 becomes two `nop`s.
- **Why:** so that several clients run on one PC (testing). Not needed to
  play.

### 3. The world-hash interval, 100 ms to 50 ms

- **Where:** one byte at 0x27CC53, the default of
  `-hash_check_interval_in_ms` (`mov dword [esp+18h],64h` at 0x27CC4F).
- **Why:** a stock client reports the hash of its world for every second
  50 ms tick, on a phase of its own. Two clients on opposite phases never
  name the same tick, and the server cannot compare their worlds. With 50
  every client reports every tick (`../docs/MATCH-SYNC-026G.md`). The key on
  the command line still overrides it.

### 4. The snapshot upload (needed for any match)

- **Why:** 0.26g matches are lockstep: every client simulates, the server
  only relays inputs. A client can start or rejoin only from a snapshot of
  the world, and the original server made that snapshot itself. This server
  does not simulate the game, so a client must send its world when the
  server asks. A stock client has no code for that; without the patch the
  world stays frozen and no match starts.
- **Where:** two 5-byte jumps, at 0x27AEA1 (in `on_match_ready`) and at
  0x27A505 (the 0xF6 case of `on_match_packet_received`), into 420 bytes of
  new code that serializes the client's world with the game's own functions
  and sends it in chunks (0xE0).
- **Where the new code goes (default, `--cave=section`):** a new PE section
  `.srp` after `.reloc` (VA 0xA425000, 0x200 bytes of file). The section
  table gets an 8th entry, `SizeOfImage` grows by a page, and the
  Authenticode blob moves 0x200 bytes towards the end of the file, where the
  security directory finds it again. Nothing of the original code is lost.
- **The fallback (`--cave=hash-mismatch`):** the code overwrites
  `game_world_core::on_hash_mismatch` (0x325A60), which only the branch the
  second hook replaces could reach. No header changes. For a client that
  misbehaves with one more section; not needed so far.
- Base relocations that overlap rewritten bytes are made no-ops, and the PE
  checksum is recomputed.

### 5. The login certificate (a file, not an exe patch)

- **What:** `survarium_login_server.crt` goes over
  `game/resources/ssl/survarium_login_server.crt`.
- **Why:** the client accepts a login server only if its certificate
  verifies against that file. The file the 0.26g game ships is of another
  key and ran out in 2015. This one is the game's own name issued again
  (valid to 2037); its key is in `srp-021d/certs/`. The 0.26g login server
  no longer uses TLS (`docs/notes/sign-in-cipher.md`), so srp reads neither.

### 6. The minimum video-memory check

- **Where:** `jae` at VA 0x106411 (file offset 0xF5811) becomes `jmp`:
  `73 0F` → `EB 0F`.
- **Why:** the client otherwise calls its fatal warning when detected
  video memory is below 320 MiB, which can prevent startup under Wine.
- **What stays:** the function returns the detected video-memory size;
  its existing 320 MiB fallback for an unknown size is unchanged. The
  allocator launch options above still apply.
- Included in both full builds (`section` and `hash-mismatch`).
  `--cert-only` keeps the original check. The self-test verifies the jump
  target, unchanged return paths, and absence of overlapping relocations.

### 7. The patch revision in the sign-in

- **Where:** `mov cl,[9DAE9Eh]` at VA 0x380862 (file offset 0x36FC62) in
  `sign_in_on_connected` becomes `mov byte [esp+27h],REVISION` / `nop`:
  `8A 0D 9E AE 9D 00` → `C6 44 24 27 01 90`. The base relocation under
  it (0x380864) is disabled.
- **Why:** nothing a client sends tells a server which patches its exe
  has. The first login message has a 12-byte version field, `0.26g0` and
  six zero bytes; the patch puts a revision number into byte 7 of it.
  The text stays `0.26g0`, so a server that does not read the byte takes
  the exe as before, and an exe without this patch says 0.
- **What reads it:** the login server writes it in its log
  (`Client version: 0.26g0, patch revision 1`). It refuses nobody for it.
- **The number:** `REVISION` in `patch_026g.py`, the last release's.
  Revision 1 introduced this field; revision 2 adds the optional embedded
  login server; revision 3 the battery rule (patch 9); revision 4 the two
  start-up sites (patch 10). Each release has a number of its own, the live
  exe's + 1 (`patch_026g.py --revision=<n>`, which changes this byte
  alone), and sets `REVISION` to it once it went out (the table above), so
  that the clients before and after it can be told apart.
- It is what the exe says of itself, not proof: a changed exe can say
  anything.
- Full builds only; `--cert-only` keeps the code. The self-test works the
  field out from the instructions that fill it. Tried on 2026-10-12: a
  game with the revision-1 exe signed in to a local server, which logged patch
  revision 1 (a client sending the stock field: 0). Evidence: `../docs/notes/client_patch.md` section 6.

### 8. An embedded default login server (optional)

- **Where:** the missing-server error at VA 0x1EB25B becomes a jump to a
  51-byte stub after the snapshot upload, followed by the address string.
- **When:** only when neither `-server` nor `-replay` was supplied. Explicit
  options keep their original behavior, including invalid-address handling.
- **How:** the stub initializes the parsed `server` key's 512-byte buffer,
  end pointer and string type, then rebuilds the temporary string and repeats
  the original option read from 0x1EAE2D. It uses relative addressing, so rebasing works.
- Both full variants support it. The PE section grows when needed, and the
  existing relocation and checksum handling covers the new hook. Build
  hashes depend on the embedded address.

### 9. The battery rule of modes 2 and 3 (the last battery)

- **Where:** two instructions of the rule's container event handler
  (0x313A50) become `nop`s: `jnz 313B3Bh` at 0x313A62 (6 bytes) and
  `mov byte [ecx+160h],0` at 0x313B34 (7 bytes).
- **Why:** when a team's count reaches the number of batteries, the rule
  stores its completion time and clears a byte that every container asks
  before it lets anybody use it; from then on it counts no event. Neither
  of the two is part of the world a client saves and loads. A client plays
  a tick, and plays it again when an older input of another player arrives
  (a rollback): the battery is in the player's hands again and the count is
  one less again, but the byte stays cleared. So the last battery cannot be
  put in on the replay, and nobody can put a battery in or take one out
  for the rest of the match. Seen on the server: the kept logs to
  2026-10-13 11:00 UTC have 19 matches in which a team had all batteries
  but one: 14 ended on time with that count, 5 by the rule with all of
  them. Two of the five were finished by a player alone (the other had
  left); in three, two or three players were still in, so the last
  battery does go in when no rollback crosses that tick.
- **What stays:** the rule counts every battery put in and taken out, sets
  the completion time when a team has all of them and takes it back when
  not, which is what the 0.21d client's rule does. The containers are never
  closed. The match is ended by the server, 3 s after it reads the full
  count, as before.
- **Run outside the game:** `run_battery_rule.ps1 <exe> [<exe> ...]` (removed 2026-11-26, in the git history) (the
  32-bit Windows PowerShell) copies the handler's 238 bytes out of an exe
  and calls them on a made-up rule object: nine puts, the tenth, a
  rollback of the count, the same put again, a take, a put. With a
  revision 2 exe (the players' download until 12:22 UTC of that day) the
  replayed put is not counted
  and the byte stays cleared; with revision 3 it is counted, the byte
  stays set, and a take sets the completion time back to none (run on
  2026-10-13, Windows 11).
- **State:** written on 2026-10-12; patch revision 3. Built and
  self-tested, the handler run outside the game; in the players' download
  since 2026-10-13 12:22 UTC. **A match played to a team's last battery
  with it was not watched yet.** A client without it and a
  client with it stay in step until a team's last battery goes in, and part
  there (the server then starts the fewer of them from the others' world).
  The login server writes each sign-in's revision into its log, so the
  two can be told apart there; it does nothing else with it.
- **Who gets it:** a game started through the launcher takes the new ZIP
  by itself at its next start. A game with a download from before the
  launcher (2026-10-13 09:50 UTC) keeps the old rule until its player
  takes the ZIP once more; on 2026-10-13 most accounts still signed in
  with revision 0, the first download.
- Evidence: `../docs/notes/match.md` section 26,
  `../docs/notes/client_patch.md` section 3.9.

### 10. A start with a Documents folder the game may not write to

- **Where:** two sites, eight bytes, no added code.
  `xor ecx,ecx` / `jmp short 46B12h` at VA 0x46B0B (file offset 0x35F0B)
  in `vfs::mounter::finish` becomes `jmp short 46B36h` / two `nop`s:
  `33 C9 EB 03` → `EB 29 90 90`. The address in `mov eax,9DB51Ch` at VA
  0x851CC7 (file offset 0x8410C7), the initializer of the option
  `-record_journal`, becomes 0x9DBF0C: `B8 1C B5 9D 00` → `B8 0C BF 9D 00`.
  Its base relocation stays: the new value is an address too.
- **Why:** the game keeps its settings, its log and a journal in the folder
  `Survarium` of the player's Documents folder, and no option moves it.
  A game that could not write there stopped two seconds after its start,
  before the sign-in, in one of two ways (two crash reports of one player,
  2026-10-13):
  - The folder is not there and cannot be made. Its mount (`user_data`)
    fails and has no root, the engine still announces it as mounted, and
    the receiver reads a null pointer: access violation at 0xF9A8F.
  - The folder is there, but a file cannot be made in it. The journal
    `Survarium_<Windows user>.journal` is made anew at every start, and
    the failure is a fatal assertion: "failed opening file … with open
    flags:create_always+read_write", a breakpoint at 0x40141.
- **What the patch does:** a mount without a root is not announced, and
  the journal is not recorded unless the game is started with
  `-record_journal=1` (the exe's own option; "1" was its default). Such a
  game starts and can be played. Its settings are not saved. The crash
  reporter of the download (`client/bugtrap`) tells the player so at the
  game's start, with what to do (its README, "Start-up notice").
- **What is lost:** the journal, a recording of a session's input and
  packets that only the same build's `-replay_journal` reads. It was
  overwritten at every start and nothing here uses it.
- **Does not change** what a match computes: revision 4 and revision 3
  play together.
- **Tried** (2026-10-13, Windows 11, the built exe, 28 s each, to the
  sign-in screen): a Documents folder that refuses new folders; a folder
  `Survarium` that refuses new files; an ordinary folder (no journal file
  is made); the same with `-record_journal=1` (the journal is made). No
  crash in any. Before the patch the first two give the two crashes
  above, with the addresses and registers of the reports.
- **Not tried:** a sign-in, a match, and saving the options into a folder
  that refuses the file.
- **What makes a Documents folder like that** is not known from the
  reports. Windows' "Controlled folder access" does it to a program it
  does not know, and so do file rights on a Documents folder moved to
  another drive.
- **State:** patch revision 4; in the players' download since 2026-10-13
  15:36 UTC, together with the crash reporter that has the notice. The
  first sign-in with revision 4 on the players' server was logged three
  minutes later.
- Full builds only; `--cert-only` keeps both. Evidence:
  `../docs/notes/client_patch.md` section 3.10; self-test check 14.

### 12. A game that goes on without the focus (patch revision 5)

A 0.26g game whose window is not the active one stands still. Its logic
thread calls `game::tick` only while `is_application_active` says yes
(`engine_world::logic_tick` 0x1A030; the call at 0x1A0E1, `test al,al`,
`jz 1A113h` at 0x1A0EE). Otherwise it only sends what is queued and keeps
the lobby link up (`docs/notes/transport.md` section 6.1): the link looks
healthy and nothing of the match moves. When the player comes back the
game makes up the time at once (its log says `eating time: N`).

In a match that is a player the others see frozen, who is resynced or
taken for gone on the way back. With the late join it is worse: before a
newcomer enters, every game in the match has to prepare for it and say so,
and a game without the focus says nothing, so one player who looks at
another window holds every join up until the server gives it up after 60 s.

The patch: the `jz` at 0x1A0EE becomes two nops (`74 23` -> `90 90`). The
call and the test stay. It is in the builds of patch revision 5 only
(`RUN_UNFOCUSED` in `patch_026g.py`); `--no-late-join` gives the revision 4
exe as before.

Measured on one PC, 2026-10-14, one game in the lobby of the test server,
windowed 1280x720, 15 s each (`eating time` is the game's own word for a
freeze it makes up):

| | without the patch | with it |
|---|---|---|
| Window not in front | froze: `eating time: 18.4`; 101 % of one core | no freeze; 46 % of one core |
| Window minimised | froze: `eating time: 15.6`; 100 % of one core | no freeze; 146 % of one core |
| Back in front | went on | went on |
| The mouse, window not in front | Windows' cursor shown, free on the whole desktop, also over the game | the same |

**Not run:** a match (so: mouse look and the cursor in a match, a fight
seen by the others while one game is not in front, a join with a game not
in front); exclusive fullscreen (`r_fullscreen on`) with alt-tab; another
graphics card. Known cost: a minimised game uses about half a core more
than before. Sound goes on while the game is not in front.

### 13. Three faults of a match that takes players in (patch revision 6)

Found on 2026-10-13: the first two in the first hour of late joins between real
players, the third on the test server the hour before.

**The scoreboard without the newcomer.** The hud's lists of players are
made once, by 0x234880 when the match is ready: the scoreboard
(`root.list_set_players`), a second list (`root.set_players_list`) and the
enemies' markers (`root.set_enemy_icon_ids`). Their loops end at the count
of players there is then. The late join raises the count and nothing made
the lists again: the players of the match did not see the newcomer in
their scoreboard (the newcomer, whose game made its lists after loading,
saw everybody). Now `install_context` calls `rebuild_lists` when the
newcomer has its place: it builds 0x234880's frame and goes into that
function where the lists are made (0x234E71), and a jump at 0x23572B
(`lists_hook`), right after the third list, takes that run out through the
function's own release of its two arrays and its own return. Nothing else
of 0x234880 runs again: not its subscription, not `root.reset`, not the
hud's items. The rows' numbers come back with the game's own refresh
(0x236D30, every tick the list is shown).

**A game that was given a newcomer died** (access violation at 0x399A8,
reading 0x20). A model that was in the scene was moved
(`scene::update_model` 0x14FED0, the tree's `move` 0x3A1C0) to a place of
numbers that are no numbers (the stack of the dump is full of them). The
tree then finds the box outside itself and grows to hold it
(`update_bounds` 0x396F0): it takes a node for a new root and doubles its
size until that reaches the size it worked out, which for such a box is
infinity, so it never does (`xmm3`, the size, is infinity in the dump).
The scene's trees have 1024 nodes each and nothing behind them (0.26g's
are fixed pools; the engine's older source, `loose_oct_tree.cpp`, asks the
heap), so the list of free nodes ends and the next one is read through
null. A bigger pool would end the same way. Which model, and why its place
was not set, is not known: the other game of that match took the same
newcomer and lived, and so did both games of the join before. The
newcomer's own game loaded the world twice and neither time got as far as
agreeing on a tick with the others (the joins that completed took about a
second for that); the first time it stopped answering 5 s after its world,
50 s before the server gave the join up. Its player reports the same tree
out of nodes while loading (their dump was not seen here). A jump at
0x39E52 in `loose_oct_tree::insert` (`box_hook`), the
one way a box gets into a tree (`move` goes through it too), takes a box
with a not-a-number or an infinity in it as a box of two metres at the
origin; the next move of the object puts it where it is.

**A game whose join the server gave up died** (access violation at
0x15EE8D, writing 0xD1; seen on the test server, in a game that had loaded
a match and was sent back before it was let in). `scene::remove_model`
0x14FF60 looks the model up in the scene's list; when it is not there it
writes "remove_model: model is not inserted now" and goes on all the same,
and erasing the list's end moves what lies after it and adds to a
reference count through it. The tree's erase before that did not fault, so
the model's object was in a tree: LIKELY the model is another scene's,
which holds it. The first instruction of that branch (0x14FF9B) is now a
jump to the function's own end (0x1501F2), where it lets go of the model
it was given (the pointer comes by value, the function counts it down) and
returns: this scene is not touched, the other lets go of the model in its
own time.

Checked: `selftest_026g.py` (682 checks) and `check_revision6_026g.py`,
which runs the three with Unicorn on made-up objects: the three lists made
again for 2 to 20 players, every value released once, registers and stack
as before, no slot of the frame read that nothing wrote, the hud and the
options not written, a hud of another match left alone, the game's own
start of a match unchanged; twenty boxes; a model in the scene, and one not
in it held by two and by one (one count less, the model's end called for
the last and only then). `check_late_join_026g.py` passes as before. Read
in the game's own ActionScript (`hud.swf`, `player_icons.swf`,
`replay_player.swf`, decompiled): each of the three lists replaces what
the movie held (`PlayerList.addPlayersList` sets `_players` and makes both
teams' data anew, keeping which row is the player's own;
`set_players_list` makes a new data provider; `set_enemy_icon_ids` sets
the array), and a row's kills and deaths come with the next
`list_update_player`, which the game sends for every place each tick the
list is shown (0x23B421, `[hud+0BAh]` = `root.show_player_list`). A
newcomer's marker is made by the install itself (`player_ready` 0x1F29D0
calls 0x23BD60, `root.create_player_icon`). **Not run: a game.**

A newcomer has its row from the moment its place is prepared, before it is
let in; one whose join fails keeps the row, as a player of the first
roster who never loaded does.

### 14. A newcomer's grenades and traps (patch revision 7)

Found on 2026-10-14, in the first hour of revision 6: a player with
grenades in its kits was taken into matches being played four times and
never let in, while six players without them were. In revision 5 the games
already in such a match died as well.

**The cause.** The world saves and loads its game objects in the order of
one list (core+0x18914 the first, +0x18918 the last; `0x2D2699` saves into
the state's "game objects" bytes, `0x2D2B74` loads, each object reading as
many bytes as it wrote). The game appends to it: a slot's grenades and
traps when the slot is bound (`grenade_core` 0x303820 and the trap item
0x3067A0, one node for each of a stack, called from the inventory's bind
0x2FC7D0), and then the map's objects (0x285750). So a match's start gives
the slots' objects first and the map's after them. The late join binds a
newcomer's slot when the map's objects are in the list already: the games
in the match had the newcomer's grenades after them, and the newcomer's own
game, which starts with its slot, before them. One game's world was read by
the other's objects in another order, the hashes of the two never agreed,
and the server never let the player in. Seen in the worlds the players'
server kept: six zero bytes at the very end of the game objects after such
a player's place was prepared (six grenades, one byte each untouched),
where a match's start has its grenades in front. An object that reads a
byte not its own can take it for a thrown grenade and read a place of
numbers that are no numbers after it: LIKELY the crashes of patch 13's
second fault. Medkits, oxygen, artefacts and weapons are saved inside
their player's own block and were never part of this.

**The order.** `bind_slot_reserved` (the code every slot is bound through,
at a match's start and later) puts the list aside, lets the game bind the
slot into an empty one, and puts what was aside behind the slot's nodes. A
slot's grenades and traps are in front of everything the list held, so the
list is the same in every game whenever a slot was bound: the newest
slot's first, the map's objects last.

**The states to roll back to.** A game keeps the states of the last half
second and loads one whenever an input for a past tick arrives. Those
saved before a slot was added have no bytes for its objects, and a load
would read every object after them out of step. `lj_native_install` counts
the nodes the slot added and puts as many zero bytes in front of the game
objects of every kept state (core+0x2FBC, item+0xBDF30): a grenade or a
trap nobody has touched saves itself as one zero byte
(`grenade_core::serialize` 0x303DA0, `booby_trap_core::serialize`
0x3052E0). A state with no room for them is left (the buffer is 8192
bytes; the largest seen is 525).

**Revisions.** The order is another one than revisions 5 and 6 keep when
two slots have grenades, so a game of 7 and an older one part as soon as
one of those is thrown: a server asks for 7. While the games of a match
install a new place their worlds differ for a moment (a game with it, a
game not yet); the match server does not judge hash reports then
(`Game::installing`), where it resynced a game that was a second or more
behind the others with a world of the other kind.

Checked: `check_late_join_026g.py`, with Unicorn on made-up objects. The
game's own binders (slot, kit, inventory, grenade item and grenade, trap
item) run on kits with grenades and traps: slots bound at a start, the
map's objects added, slots bound after them, and each time the list is the
newest slot's objects, the older slots', the map's, every link there and
back right and every id of its place's range. The whole install runs for
newcomers with 2, 1, 9 and 2 such objects into a world with two saved
objects and four kept states: each state has the zero bytes in front and
its size, one that fits to the byte too, one with no room is untouched,
and a newcomer with none changes nothing. Seven copies of the code with
one thing broken each all fail that check. The one zero byte is the
game's own word: a grenade and a trap as their constructors leave them,
saved and loaded by their own code there, write that byte and read it
back with no change (a thrown grenade and an armed trap fail it).
`selftest_026g.py`: 682 checks.
The match server's tests: two new ones (games that install a place five
seconds apart are not resynced for it; a game really out of step meanwhile
is resynced afterwards), both failing without the change. **Not run: a
game.** Not known: whether anything else of a grenade or a trap differs
between a slot bound at the start and one bound later (none was found in
the code read); what a join does while a grenade is in the air.

### 15. The game's clock is brought up faster (patch revision 8)

A game's clock is a timer the server sets when it gives the game a world,
and corrects afterwards (0xE7: so many ms behind, or ahead). The game makes
a correction up by running its clock a little faster or slower than real
time, and by how much is a setting of the game itself:
`time_floating_factor`, a console variable (the object at 0xA9D0D0), 0.05
in the original, from 0.001 to 0.5. The `game` constructor copies it into
the timer once (0x1E9848, timer+28h), and `set_offset` (0x1EE9E0) runs the
timer at 1 + it, or 1 - it, for `offset / factor` ms. Nothing else reads
it, and it is not among the settings the game keeps in `user.cfg`.

**Why it matters.** A game that is given a world starts behind the match
clock: the world is its uploader's of half a second ago, the clock is put
350 ms past it, and the wait for the game's answer to the new time and the
way there come on top. The further away the player, the more: about 260 ms
at a round trip of 22 ms, 465 ms at 196 ms, 540 to 690 ms at 300 ms
(players' server, 2026-10-14). The match server drops every input that
comes more than 250 ms after its tick. So while the clock is on its way
the player's keys do nothing: for about a second in the first case, 6 to
9 s in the second, 13 to 15 s in the third, after every start, every late
join and every resync. A player at 196 ms whose link stalled every 10 to
20 s was resynced twelve times in four minutes and was out of step or
without keys for most of them.

**The patch.** The default becomes 0.3: four bytes of data at 0xA799C8
(`cd cc 4c 3d` to `9a 99 99 3e`), no code, no address. 465 ms are made up
in 1.6 s instead of 9.3 s; the clock runs at 130 % of real time for that
long, or at 70 % for a correction backwards. Only in the builds with the
late join (revision 8).

**Revisions.** Nothing that a match computes reads the factor: a game of 8
and a game of 7 play one match, and a server need not ask for 8. The match
server times its corrections by the revision a game signed in with
(`match_msgs::clock`, `docs/notes/match.md` section 29): when it measures
the clock again, and for how long it puts a resync off because a clock is
on its way. A game whose revision it has wrong is brought up all the same,
each correction being the lag that is left (two tests).

Checked: `selftest_026g.py`, 700 checks (check 16: the four bytes; the
console variable's name, its value's address, its least and its most; the
constructor as the value's only reader and the timer field it fills;
`set_offset` and the 0xE7 handler; no relocation under the bytes). Against
the revision 7 exe of the same server the build differs in the revision
byte, those four bytes and two bytes of the PE checksum (compared byte by
byte). The match server's tests: a game of each factor put 400 ms behind is right
after 8 s and after 1.3 s, in one correction, never a ms too far. **Not
run: a game.** Not known: how a game looks and sounds while its clock
runs at 130 % or at 70 % for a second or two; whether anything limits how
many ticks one frame may play (the load after a sync plays seven at once).

### 16. A newcomer's score on the scoreboard (patch revision 9)

The score in a player's row of the scoreboard (Tab) is the game's own
count, not the server's: the statistics handler adds each event's points
to the place's score as it happens (`on_event`, 0x26DB80), and works every
score out again from the statistics whenever the game loads a kept state
(`recalculate_scores` 0x26DC30, from `deserialize` 0x26DB60), which it does
whenever an input for a past tick comes. But it works out only as many
places as the roster had when the match began: `start_match` (0x26D8D0)
copies that count, and the late join raises the roster, not this copy.

**Why it matters.** Seen on the players' server on 2026-10-14: on the
scoreboard of a player who was there from the start, every newcomer had 2.7
to 4 times its score (1088 for 327, 467 for 116), because every rollback
over one of its kills added the kill once more; a newcomer with no kill had
953, a score of an earlier match left in its row. The results screen, the
rewards and the quests are the server's and were right; the starting
players' scores, and every kill and death, were right too.

**The patch.** The count `start_match` keeps becomes 20: `mov al,[edx+577B5h]`
at 0x26D8F3 becomes `mov al,14h` and four nops. Every place's score is then
worked out again at every state loaded, and at a match's start every row
is told a 0. Places with no player have zero statistics, so a 0 that is
never told again. The shared statistics' own count, which rewards and
events read, stays the roster's. Only in the builds with the late join
(revision 9).

**Revisions.** The score is neither in the world nor in its hash: games of
9, 8 and 7 play one match, and a server need not ask for 9.

Checked: `selftest_026g.py`, 733 checks with patch 17's (check 17: the six bytes; how
`start_match` uses the count, and the shared count's copy beside it; the
handler's `deserialize` and `recalculate_scores`; its vtable; every reader
of the count in the code; no branch or address into the six bytes).
`check_late_join_026g.py` runs the game's own `start_match`, `on_event` and
`deserialize` on a made-up handler: a newcomer that scores 13 in a tick has
13, 26 and 52 after 0, 1 and 3 rollbacks in the original and 13 each time
in the build, and every row starts at 0 in the build only. Against the
revision 8 exe of the same server the build differs in the revision byte,
the six bytes, one byte of patch 17 and the PE checksum (compared byte by
byte). **Not run: a game.**

### 17. The team points during the countdown (patch revision 9)

While a match waits or counts down ("Awaiting match start"), the hud shows
the countdown and nothing else of the match: `game_world_ui::update_ui`
(0x23B200) jumps from the countdown to the players' rows (0x23B328), past
the drawing of the team points (0x2364C0), Team Deathmatch's last players
(0x236610) and the respawn time (0x236C30), which play goes through. The
hud's state has the match's own numbers then (the rules fill it every
tick), but the bars kept the last match's until play began: seen on the
players' server, 63 and 53 under the countdown, the end of the match
before. The original game's code (0.21d's is the same), not srp's.

**The patch.** The jump goes to those three drawings instead
(`jmp 0x23b421` at 0x23B328 becomes `jmp 0x23b383`, one byte of its
displacement), which then go on to the rows as play does; the match time
and the start's tip stay out. They draw then what the first refresh of
play would: the start's team points (150 and 150 in Team Deathmatch, 0
and 0 with batteries); the last players, which the hud movie hides while
a team has tickets; and a respawn time of 0 (no player waits for one
during a countdown, as the saved worlds of a real match show), an empty
text. Only in the builds with the late join (revision 9).

**Revisions.** Nothing a match computes: it plays with 7, 8 and 9 alike.

Checked: `selftest_026g.py` check 18 (the five bytes; both paths of the
original around them; the calls from the new target to the rows and no
branch leaving elsewhere; each call's `ret`, so both paths reach the
target as deep; the three hud movie functions; no branch or address
inside the jump). `check_late_join_026g.py` runs the game's own
instructions from the countdown's test to the rows on a made-up hud, the
functions taken at their entry, for modes 4, 3 and 2: in the original the
countdown calls the pregame's two alone, in the build then the three play
calls, with the same arguments; play is the same in both; the stack, the
registers it keeps and the player's count end as they began; given the
original for the build it fails. **Not run: a game.**

### 18. The weapons' random state at a spawn (patch revision 10)

Seen on the players' server on 2026-10-14 (match 0x1ce45cbe): the players
taken in late went out of step six times, each time when another player
respawned into a kit he had used before the newcomer's world was made; the
newcomer's world then differed from the others' in four bytes, that kit's
weapon's random state.

**The cause.** A weapon's random state (boost's `minstd_rand` at
weapon_core+0x5BC: the spread of its shots draws from it) is 1 from the
weapon's constructor, is changed by shots, and is read from a world by the
weapon's deserialize; nothing else sets it, a respawn neither (it keeps the
kit's weapon objects). A place has a player object for each of its three
kits, and a world holds the current kit's alone. So a game that loaded a
world during a match (a newcomer, a game that was resynced) had every other
kit's weapons at 1 where the games that had played them had drawn from
them, and the respawn into such a kit put it out of step at once. The same
in any game after a rollback over a respawn into another kit.

**The patch.** The respawn rule's spawn (0x316DA0, every respawn rule's
slot +0x5C; every spawn of a match, the first too, and every replay of its
tick goes through it) makes the new kit current, initialises its player
(the inventory set up from the profile) and then puts it into the world.
Between the two, the five bytes at 0x316EA0 (`mov edx,[esi]` /
`mov eax,[edx+20h]`) become a call into `weapon_random_hook`
(`late_join_026g.asm`, 118 bytes at offset 3712): each weapon of the
player's inventory (an item whose vtable+0x70 is weapon_core's bind
0x2E30F0, which only the vtables of weapon_core and the client's weapon
hold) gets the state

    h = ((place << 16 | kit << 8 | slot) * 0x85EBCA6B) ^ (time * 0x9E3779B1)   (mod 2^32)
    state = (h ^ h >> 15) mod (2^31 - 2) + 1                                     (1 .. 2^31-2)

from the player's place and kit, the slot and the spawn's time (the
place's respawn time, which is in the world), the same in every game; then
the two instructions. Nothing else is written. Only in the builds with the
late join (revision 10).

**Revisions.** What a match computes changes at a match's first spawn: a
game of 10 and one of 9 or before part there. **A server asks for 10**
(`SRP_MIN_PATCH_REVISION=10`), put
up with the ZIP. The match server needs no change (its clock factor and
the late join take 10). A late-join exe built by hand (`0x80`) is let in
and has not the patch.

Checked: `selftest_026g.py`, 760 checks, 787 with patch 19 (check 19: the five bytes; the
spawn around them and the registers it leaves; the respawn rules' vtables
and tick; the player's initialize and the inventory's 23 slots; the
weapon's constructor, the bind's two vtables and their RTTI names; every
[register+5BCh] of `.text`, five; the hook's code; nothing aims inside the
five bytes). `check_late_join_026g.py` runs the game's own spawn on made-up
objects as two games, one whose new kit's weapons were drawn from and one
whose are at 1, for kit changes, protection times, places and times: the
build gives both the formula's states, after the initialize and before the
player is in the world, and changes nothing else; the game's own
`uniform_01` then draws the same numbers in both; the original leaves them
apart; the original and three copies of the build with one thing broken
fail it. Against the revision 9 exe of the same server the build differs in
the revision byte, the five bytes, the hook's 118 bytes and two bytes of
the PE checksum. **Not run: a game.** Not covered: the single-player
respawn rule (the test mode `loopback_client` alone). Evidence:
`../docs/notes/client_patch.md` section 3.18.

### 19. A first world's kit choices and inputs (patch revision 10)

Reported for the matches after 0x1ce45cbe (2026-10-14): of fifteen late
joins five were out of step from their first tick and never let in; for two
a newcomer's world with one player's next kit changed gave the newcomer's
reported hash byte for byte.

**The cause.** A game's first world of a match (a newcomer's, a game's that
comes back, and every game's at a match's start) gives each place of the
world an entry at the world's time in its input list and in its list of kit
choices (0x2D4AB0 and 0x2D4B50, from deserialize 0x2D0B70). The kit choice
was the kit in use, not the one the world has chosen for the next spawn,
and both entries went at the newest end of their list even when it held
newer entries (relayed between the server's 0xE5 and the world), where
every other writer keeps the lists in time order. Each tick the place's
next kit is the newest entry at or before the tick, looked for from the
newest end: the world's choice, and a choice relayed for later, were both
hidden by the kit in use, and the newcomer respawned that player in
another kit than the other games did.

**The patch.** The two calls (0x2D1050, 0x2D1055) go to `first_load_input`
and `first_load_kit` (`late_join_026g.asm`, offsets 3840 and 3920, 178
bytes): the same input entry, the kit choice being the world's next kit
(place+0xD), each put before the oldest newer entry with the game's own
allocator and insert (0x1FCB60, 0x2D4850); an entry of the same time is
given the value, as before. With no newer entry the lists are what the
game's own left, but for the kit choice's value. Every game that loads the
same world, the starters of a match too, makes the same entries; a kit
chosen before a match's first world is no longer reset to the kit in use
(in every game of revision 10 alike).

Checked: `selftest_026g.py` check 20 (787 checks in all, 814 with patch 20).
`check_late_join_026g.py` runs the game's own block of the first world
with its allocator and insert on made-up lists, then the places' own tick:
in the build the lists are in time order and the next kit after each tick
is what a game that played has (a choice before the world, one relayed for
later, empty lists, an entry of the world's time, every entry newer, the
pool full); in the original the later choice is hidden by the kit in use;
the original and three broken copies fail it. **Not run: a game**, nor the
reported hash reproduction with this exe. Evidence:
`../docs/notes/client_patch.md` section 3.19.

### 20. A weapon's state that a respawn kept (patch revision 10)

Reported by the analysis of the evening matches of 2026-10-14: in 0x47d5fa35
most of the stale-kit desyncs were not of the random state (patch 18): six
games each at two respawns. The saved worlds of those ticks differ in a
second field of the kit's weapon in slot 10, `m_last_tick_time_in_ms`: -1 in
the games that had loaded a world during the match, the time of its last use
in the others (also 0x3c67147b, and 0x4301ed65 where the random states were
equal).

**The cause.** A world holds the current kit's player alone, and a weapon
keeps fields through a death and a respawn that the initialize does not set
again: the time it was last ticked (only the weapon in hand is ticked; the
activation of the weapon put in hand sets it to the spawn's time), the fire
mode and the kind of ammunition the player chose in a kit. Each is in the world's bytes, so a respawn into a kit used
before a game's world parted that game from the others. (The removal of the
player before a spawn already puts each magazine and chambered round back
into the ammunition stack, 0x2E18E0.)

**The patch.** At 0x316E57 in the respawn rule's spawn, the load of the
initialize's call (`8B 16 8B 52 1C`) becomes a call into `kit_state_hook`
(`late_join_026g.asm`, offset 3168, 129 bytes). Before the initialize, each
weapon of the new kit gets -1 as the time of its last tick (the
constructor's) at every spawn, and at a spawn into another kit than the one
before also the constructor's fire mode and ammunition kind, and as a safety
(LIKELY no-ops) the magazine, chamber, aim, recoil and the activation's
other fields (`KIT_STATE_FIELDS` in `patch_026g.py`). The initialize then activates the weapon it puts in hand
as a new one. A respawn into the same kit keeps the fire mode and the
ammunition kind: that kit's player is in every world.

**What changes for a player**, exactly two things, both only after a
respawn into another kit: the kit's fire mode is forgotten (mode 0, the
first of the weapon's own list: always one it has), and the kit's
ammunition kind is forgotten (kind 0, the first of the kit's own matching
ammunition: always one it carries). Edge case: when kind 0's rounds are used
up and another kind has rounds, the weapon spawns empty on kind 0 and goes
to a kind with rounds only at an input with action bit 20h or 40h (PROVEN
that it waits; which keys NOT PROVEN, LIKELY fire or reload). No round is
lost or added and the server's ammunition count does not change. Not proven:
rounds in a magazine of a weapon with no ammunition item would be dropped
(no way to load such a magazine was found).

Checked: `selftest_026g.py` check 21 (814 checks in all).
`check_late_join_026g.py` runs the game's own spawn with both hooks on
made-up objects as two games (a kit's last life left in one, a new weapon
in the other): in the build the new kit's weapons are alike in both at the
initialize and nothing else changes; the original and five broken copies
fail it. **Not run: a game.** Not covered: a player who left and came back
(the place's profile, its storage of stacks and the conditions kept in it,
is in no world while he is away), the other items' own timers (artefacts,
medkits, oxygen tanks: none differed in the saved worlds), a weapon's state
machine and scope. Evidence: `../docs/notes/client_patch.md` section 3.20.

### 21. Team Deathmatch's rule counts a death after its own end (patch revision 11)

Seen live on 2026-10-14/15 (match.md section 37): in two matches a team ran
out of tickets, its players died one by one and one dead player of the team
stayed in the rule's alive mask for the rest of the match, so the match
ran to the time limit though the team was out. The rule's death handler
(`tdm_rule_core` event 1, 0x316090) returns at once when its completion
time (+0x12C) is set; the end test sets it when a team has no tickets and
no player alive; it is not serialized, so a rollback over the death that
completed the rule leaves it set and the replay of that death is skipped
(the same as patch 9 for the batteries).

**The patch.** The `jnz` at 0x3160F1 (six bytes) after `cmp dword
[esi+12Ch],-1` becomes six nops: every death is counted (the ticket, the
alive mask, the respawn flag, the end test, which sets the time again,
later). Nothing else reads the time; the match's end is the server's, which
reads the alive mask.

**Not compatible with 10 or before:** a game of 10 does not count the death
and a game of 11 does, so they part at the first death after a team is out.
A server asks for 11 together with the ZIP.

Checked: `selftest_026g.py` check 22. `run_tdm_rule.ps1` (removed 2026-11-26, in the git history) (32-bit PowerShell)
copies the handler, its recount and its end test out of an exe to their own
addresses and plays two teams of two through a team's last death, a rollback
(tickets and masks loaded, not the time) and the replay: the original and
the build without the late join keep the dead player in the mask and count
no later death (what the live matches showed); revision 11 clears the bit
again and counts the later death. **Not run: a game.** Evidence:
`../docs/notes/client_patch.md` section 3.21.

### 22. A field-of-view setting (patch revision 11)

The game already had most of a FOV setting. The video options' constructor
(0x262929) makes option 7, a float slider of snap 1 labelled
`st_fov_option` in all five languages ("FOV", "Sichtfeld", "Поле зрения",
"Поле зору"), and names its console variable "fov". No console variable
has that name, so the option was never shown, and the camera's projection
multiplies the zoom by a fixed 1.134464 (65 degrees, vertical). The console
variable `uro_fov` (65.0, range 0 to 100, saved in `user.cfg`) is read by
nothing. 0.10b had the setting: its projection took `cam_fov` (60 to 70)
times the zoom, which 0.26g made a constant.

**The zoom.** 0x1F3480 sets the camera's zoom at every frame to
`1 + (target − 1) × p`, p being the aim's progress (0 to 1, weapon+5FCh) and
the target a fitted scope's `fov_factor` (0.25 in all three scopes: PSO-1,
Giperon, Leupold, 4×) or else the weapon's `1 / aim_zoom_factor` (iron
sights: 1.1× for 25 weapons, 1.2× for 12, none for 13); 1 when nothing is
aimed.

**The patch.** Only in the builds with the late join (revision 11):
- (until 2026-11-06: option 7 named "uro_fov" for "fov", 0x262930; it is the
  original's dead option again, the Gameplay tab's slider of patch 83 sets
  uro_fov, `../docs/notes/client_patch.md` "The setting's slider");
- uro_fov's registration stores 50 as its least instead of 0 (0x85AE06; at
  0 the projection would divide by tan 0); the most stays 100; the
  relocation of the replaced store's address (0x85AE0D) is disabled;
- the camera's projection (0x242900) jumps at its first instruction to
  `fov_projection` (`late_join_026g.asm`, offset 576, 126 bytes), which
  passes the matrix builder (0xEEE30) the same arguments with the angle
  `65·z + (uro_fov − 65) · max(0, (z − 0.25) / 0.75)` degrees, z the zoom.
  It writes no XMM register but xmm0 and returns as the original. The rest
  of the original's body stays, never reached.

So the angle is `uro_fov` unaimed and nearly it with iron sights (at 100
a 1.1× sight shows about 90 degrees for 91), and through a scope exactly the
original's 65 × 0.25, whatever the setting: no setting magnifies a scope
more than another, and a reticle drawn for the original stays right.
Between them the angle slides with the aim, always falling as the zoom goes
in. At 65 every view is the original's. The projection is slot 0 of the
vtables of every camera (`game_camera`, `lobby_camera`,
`free_fly_camera`, `demo_camera`, `player_input_handler`), so the lobby,
spectator and replay views follow the setting too: at 100 the lobby scene
is wider and the character smaller, at 50 it is cropped. That is left so on
purpose; a player who prefers the stock lobby sets 65. Like every float
console variable of the game (the setter 0xECB70), `uro_fov` takes its
least for a value out of range or not a number: a wrong `uro_fov` in
`user.cfg` gives 50, as a wrong `sensitivity` gives 0.01.

**Revisions.** A camera is not in what a match computes, and the 65-degree
constant has no other reader; two games of 11 at different FOVs played one
match (below). Revision 11 as a whole does not play with 10 (patch 21).

Checked: `selftest_026g.py` check 23 (the two sites in place and the hook in
the original, the build and the build without the late join; the strings
and the console variable they name; `fov_projection`'s read of uro_fov, its
blend and constants, its call, its XMM registers and return; the original's
body after the hook; the five vtables by RTTI; the registration's least and
most; no branch or address inside the sites), the hook with the other
late-join hooks (check 15), and the relocation table (it differs from the
build without the late join in the two disabled entries alone).
`check_fov_026g.py` (Python `unicorn`) runs the original and the revision 11
projection, the real matrix builder included, at five settings, six zooms
(unaimed, iron sights of 1.1 and 1.2, half and nine tenths into a scope, a
full scope) and three viewports: the matrices are the formula's, a full
scope is the original's at every setting, and at 65 every zoom is the
original's. Run in a game (an earlier form of the patch, the zoom
multiplied by uro_fov, with the slider of `fov_slider_026g.py`): the lobby
and a match on a local server with a test bot, the view following the
slider, the value saved to `user.cfg`. Run with this revision's exe
(2026-10-15, a local server built from this source): two games in one
match, one at 100 with an SVD and a PSO-1, one at 50 with an SKS; the scope
and the iron sights as the formula says, and each game started with the
setting saved in its `user.cfg`. **Not run:** Windows; the Giperon and the
Leupold (their `fov_factor` is the PSO-1's); a game of 10 with one of 11.

### 23. A battery under the floor (patch revision 11)

A battery dropped by a dying carrier can end up under the floor or in a
wall, out of reach for the rest of the match. A use casts a 2 m ray from the
eye (`base_player::detect_usable_object`, 0x2D84C0) and stops at the first
wall or floor, so such a battery is never found.

**The patch.** Only in the builds with the late join (revision 11): the ray
is 4 m, the scan goes past walls and floors, and what it finds beyond one
or beyond 2 m is taken only if it is a battery whose centre is below the
player's feet and at most 1 m from them across: down to about 2.3 m,
through more than one floor too. Look down at the battery and press use. A battery in plain view within 2 m is taken as before; one
seen through a wall at one's own height is not, nor is anything else
behind a wall (containers, traps). `../docs/notes/client_patch.md` section
3.23 has the details.

**In Rust** (2026-11-07): the whole of `detect_usable_object` is the Rust
patch `use_scan` (`rust/patches/src/use_scan.rs`; until then
`pickup_below_026g.asm` at `.srp`+800h, three hooks inside the native
scan). One lohook at the function's start (`use.detect`) runs the game's
rule and patch 23's (`use_scan/rule.rs`, no address in it) over the game's
own calls, each the one the native makes, in its order (`vostok/use_scan.rs`:
the world's `ray_query`, each hit's collision group and collision
geometry, `query_objects_by_type` with the cast to usable, `can_use`, a
battery's `get_transform`, the multithreaded allocator's frees), and leaves
by the function's `ret 8`. Patch 85 (a dropped gun) asks the same scan
first: what Use takes in the game now (a battery lying by a body's gun, a
container, a crate, a trap) has no gun prompt and Use goes to the game.

**Revisions.** Every game runs every player's use: a game of 11 takes a
battery an older game leaves, so they part there; a server asks for 11
(patch 21 already made it ask).

Checked: `check_use_scan_026g.py` runs the original and the build's
scan on made-up hits (it says nothing about what the real collision world
returns); with `--against` a build of the asm patch 23 (main 87e5a379f)
answers its 72 scans the same (the answer, the point, the ray, every call
in order, the frees as a set; an across of 0.98 m is caught);
`cargo test` of the rule; `check_engine_026g.py` for its seven
functions (five virtual, their 61 vtables.tsv rows from the RTTI). Run in a game (2026-10-15, two games on Keln): a battery stuck
under the floor was picked up, with a test build that called the base
`get_transform` directly. **Not run:** this revision's exe; Windows.

### 24 to 26. The replay viewer (patch revision 11)

Three fixes for watching a `.sur` replay (`../docs/notes/replay_sur.md`). None
of them changes what a match computes, so they have no revision of their own.
`../docs/notes/client_patch.md` section 3.24 has the details.

- **24. The camera follows its player into another kit.** In first or third
  person, the replay died at the watched player's first respawn into another
  kit. The replay client's "is this place mine" slot now points at a thunk
  in int3 padding (0x242A69) that answers "the place the camera is on", so
  the camera re-attaches as a live game's does.
- **25. A weapon with a full sound queue drops the new sound.** A weapon's
  delayed sounds (64 items) asserted when full, which killed a replay about
  50 s after a seek. A cave in int3 padding (0x835A20) checks for a full
  queue and takes the game's own drop exit. This is in live games too, where
  a full queue also killed the game.
- **26. A replay's seek empties the weapons' sound queues.** After a seek,
  sounds waited behind the old timeline's (late reloads) and the
  re-simulated ones came all at once. At a user seek, `seek_clear`
  (`replay_seek_026g.asm` at `.srp`+A00h) empties every client weapon's queue
  and fx history as the weapon's destructor does. A live game never runs
  the seek.

Checked: `selftest_026g.py` (`test_replay_reattach`, `test_sound_queue`,
`test_seek_clear`); `check_late_join_026g.py` runs the seek's end on made-up
places, kits and weapons. Run in a game (2026-10-15, the replay of a 10-player
match, first person, with seeks back and forth): no crash past the old crash
points, sounds on time after seeks.

### 24. No resources.db signature check (patch revision 12)

The game checks the `resources.db` file table's signature at every start
with the survarium.com certificate's key, so an archive with a new file
stops it ("Resources archive is corrupted"). Patch 24 makes verify_sign's
call of `verify_sign_impl` at 0x135D3 (`E8 D8 F6 FF FF`) `xor eax,eax` and
three nops (`31 C0 90 90 90`): 0 is that function's "good signature", and
the `add esp,10h` after the call still takes its four arguments off. The
game then checks no signature of the archive: what it loads is what the
updater wrote, and the updater checks everything it writes by sha256. What
is signed and the call site: `../docs/notes/client_patch.md` section 0.1.

The first, never-released writing of revision 12 checked the table with
Skhid's key instead (a 413-byte routine at 0xC00 of `.srp`, a signer and the
public key in this folder). Revision 12 as built drops it: anyone can patch a check out of their own exe, so it protected
nothing the updater's sha256 checks do not. Checked: `selftest_026g.py`
check 25 (`test_db_signature`). **Not run: a game.**

### 25. The sign-in reports a stale shell_32.dll in the temporary folder (patch revision 12)

One known cheat, "Survarium 0.26e ESP NAT" (`cmtme.exe`, 2014), is an
external wallhack. It touches the game once: it writes a DLL to
`%TEMP%\shell_32.dll` and loads it into the game. As shipped it does not even
start against 0.26g (wrong window title, wrong offsets), and a player can
patch any client check out, so this is not a defence — it is a first count,
to learn whether the cheat is here at all. The file is a good signal because
the cheat never removes it, so it also marks a PC where the cheat ran before.

Patch 25 sends `sign_in_on_connected`'s last two writes of the version field
(`mov [edi+8],eax` / `mov [edi+0Ch],dl` at 0x380889) to `stale_dll_026g.asm`
at 0xE00 of `.srp`, which asks Windows whether `%TEMP%\shell_32.dll` exists
and does the two writes with the answer in byte 8: `0x80` the check ran,
`0x81` it ran and the file is there. The text still ends at byte 6 and the
revision stays in byte 7, so older servers read the exe unchanged. The login
server logs byte 8 as `cheat_flags` and warns on `0x01`. How it works and
what the flags mean: `../docs/notes/client_patch.md` section 3.25.

Checked: `selftest_026g.py` check 26 (`test_stale_dll`), and
`check_stale_dll_026g.py` runs the check on made-up machines, loaded as is
and rebased (needs Unicorn). **Not run: a game.**

### 27. The game mounts resources.db's patches (patch revision 12)

The players' `resources.db` stays the retail file. New content comes as
small archives of the same format next to it, `resources.db.patch_<n>`,
and the game mounts each of them after `resources.db` at the same place,
`resources`, in the order of n. A patch is numbered by the patch revision
that brought it (a `resources.db.patch_12` would come with revision 12), so
most numbers are missing: not every revision has content. The file system gives a path
to the archive mounted last that has it, so a patch replaces whole files of
`resources.db` and of the patches before it, and adds new files; it cannot
take a file away.

The game mounts its one archive in one place: `query_db` (0xE7D90) formats
`../../resources.db` and calls `query_mount_archive` (0xE7EF0) once, at
0xE7E3E. Patch 27 makes that call go to `mount_patches_026g.asm` at 0x400 of
`.srp`. The code first looks for `..\..\resources.db.patch_<n>` for every n
from 1 to 255, the revision being a byte (the game's own path format with
`.patch_%u` after it; `CreateFileA` asking no access, as patch 25 does), and
notes each one that is there; a missing number is skipped. A number is
missing only when `CreateFileA` fails with file not found (2) or path not
found (3). Any other failure, such as a folder by that name or access denied
(both 5) or a sharing violation (32), stops the game before anything is
mounted with "Cannot open resources.db.patch_<n> (error <e>). Please run the
Skhid launcher again." Then it queues `resources.db` with the game's own
arguments and each patch found, in order, with the same arguments but the
path. The file system runs its tasks in that order.

Every mount calls `on_mounted_resources` (0x147E0) when it is done. That
function keeps the mount in the game's world (engine_world+2D4h) and goes on
with the start-up, so only the last call may get there. Its first six bytes
become a jump into the same code: each start-up mount takes a reference (a
mount nobody holds is unmounted) and is kept at 0x800 of `.srpd`, the late
join's writable page; all but the last then return. The last calls the
game's code with `resources.db`'s mount, which the world keeps (its own
reference) as without patches, and then lets the state's reference of
`resources.db` go. So `resources.db` ends with the one reference it has in
the retail game, the world's, and each patch with one, the state's. A later
call is the game's own.

At quit nothing lets these go, as in the retail game: the game never
releases the world's `resources.db` mount. Its end (`engine_world`'s
destructor, 0x13C10 → 0x13C20 → 0x15C80) lets the shaders' masks go
(engine_world+2C0h), stops its threads and ends in 0x1135E0("", 0) →
TerminateProcess; no code of the exe lets the three mounts at
engine_world+2D4h..2DCh go, and +2D4h is read nowhere after its callback
stores it. The patches stay mounted to the end the same way.
`../docs/notes/client_patch.md` section 0.2 has the addresses.

A patch that is not there but that the exe requires stops the game too, as
one that cannot be opened (patch 49, below).

A file that is there and cannot be mounted stops the game: for
`resources.db` with the game's own "Cannot mount resources", for a patch
with "Cannot mount resources.db.patch_<n>. Please run the Skhid launcher
again." A patch that is there is never skipped. Only the exact name counts:
`.patch_014`, `.patch_0` or `.patch_256` is not a patch. A patch's name must
not end in `.db`: the game's file system keeps one handle, for whichever
path ending in `.db` it opened first, and gives that handle for every path
that ends in `.db`, so such a patch would be read from `resources.db`. What
the game does at a mount, and why later mounts win:
`../docs/notes/client_patch.md` section 0.2.

Checked: `selftest_026g.py` check 27 (`test_mount_patches`), check 15's
layout of `.srp`'s first page, and `check_mount_patches_026g.py`, which runs
both hooks, the code and the game's own `on_mounted_resources` up to its
next step on made-up folders (no patch; 1 to 3; 1 to 4 and 6; 14 and 17
alone; 255 alone; `.patch_1.db`, `_01`, `_0`, `_256`, none of them a patch;
0 to 300, of which 1 to 255 are mounted; 1 and 3 with 2 path not found; a
folder named `resources.db.patch_3`, patch 1 access denied and patch 255 in
use, each stopping before any mount; 14, 17, 20 with the first, the middle
or the last failing to mount; the retail archive failing), loaded as is and
rebased (Unicorn 2.1.4). Each ends with `resources.db` held once and each
patch once, nothing unmounted. In a game: the first writing of patch 27 (the
build numbered 14, `770f7c04…5b09`) mounted patches 14, 15 and 16 in Wine on
2026-10-16 and they worked; its quit was not watched, and this build has not
been run. The updater fetches the patch files the server lists and checks
them (`../../client/updater`), and the play scripts start the game only when
it says they are ready (`updater_skhid.exe ready`).

### 28. The transparent effects scroll their textures as in 0.29 (patch revision 13)

London's sand and fire layers (0.29 content) are forward_default materials
that move their textures over time: `use_uv_scrolling` with
`transparency_map_scroll_u_direction`, `..._v_direction`,
`emissive_map_scroll_u_direction` and `..._v_direction`. 0.26g's forward
effect ignores the switch; its g_stage effect (opaque materials) already has
it. 0.26g has the rest: the shader macro `CONFIG_USE_UV_SCROLLING` (bit 6 of
the shader configuration's byte 0Ch, the same bit g_stage sets), the
constants `uv_scrolling_parameters0/1` and the function that sends them.
0.29's shaders scroll by `scene_time * scene_slomo`; 0.26g binds
`scene_time` only.

Patch 28 adds to `effect_fstage_default_materials::compile` (0x1D8F40) what
0.29's (0x7F2600 of 0.29a3) does for the switch, and nothing else of 0.29:

- a jump at 0x1D90DC (after `use_angle_depended_attenuation` is read, before
  `compile_begin`) sets the bit when the material has `use_uv_scrolling`
  true and `use_sequence` is not on (0.29 ignores the switch for a flipbook);
- a jump at 0x1D94CB (after the uv distortion's constants) sends, when the
  bit is set, `uv_scrolling_parameters0 = (0, 0, tu, tv)` and
  `uv_scrolling_parameters1 = (eu, ev, 0, 0)` with `set_constant<float4>`
  (0x1A8900), the four values read as compile reads its numbers (a float, or
  an integer made a float), a value the material does not have being 0;
- a jump at 0x14990F in `renderer_context`'s constructor (after its last
  `register_constant_binding`, `scene_time`'s) binds `scene_slomo` to a
  constant 1.0 in `.srp`, with the game's own calls for `scene_time`; the
  binding only reads it.

The code is `forward_scroll_026g.asm` at 0xB00 of `.srp` (540 bytes, after
the replay's seek code and before the shell_32.dll check; 0xC00..0xE00 alone,
which revision 12 freed, is 512 bytes). Each jump's two instructions are
done there after the new work, every register is restored, and the image
may be rebased (the delta in ebp, as in the other caves).

What it changes for players depends on the data: the game picks a compiled
shader by a key made of the macros that `shaders/masks` lists for it, and
the retail `forward_base` entry lists no scrolling (all 495 retail
`forward_base.ps` keys have `_` in that slot). With the retail
`resources.db` the bit picks the same shader as before, and a constant the
shader does not have is skipped (`shader_constant_table::apply_bindings`
0x3D7F40). The scrolling shows only with a patch archive that adds the macro
to the masks and the scrolling shaders (the London plan, phase 2). Details:
`../docs/notes/client_patch.md` section 3.26.

Checked: `selftest_026g.py` check 28 (`test_forward_scroll`), check 15's
layout of `.srp`'s first page, and `check_forward_scroll_026g.py` (Unicorn
2.1.4, the image as is and rebased): the original's and the build's whole
compile run on 11 made-up materials (no switch, the switch false, true with
no values, four floats, integers, two values, with `use_sequence` on and
off, with uv distortion, angle fade and soft edges, a constant emissive),
the config, compile_begin and the effect compiler's calls being stubs: the
build makes the original's calls with the original's values, the bit aside,
and the two constants right after the uv distortion's, every register after
both hooks as the original's; the third hook against the game's own binding
of `scene_time` with three made-up name counts. And the byte comparison with
revision 12 (Revision 13 above). **Not run: a game**; no scrolling shader
exists in any `resources.db` yet.

### 29. "Watch replay" (patch revision 14)

The lobby's History offers a replay of a match the player played
(`../docs/notes/replay_watch.md`). The server sends the link
`replay <id> <token> <sha256> <size>` in its `9E` message (not shown), and
the movie's "Download and watch" calls `video_tutorial_link_clicked`. The
original callback (0x28CDA0) opened whatever text was in that buffer with
ShellExecute: a file, a program or a URL of the server's choice.

**The patch.** Only in the builds with the late join (revision 14): a jump at
0x28CDB6 goes to `replay_link` (`replay_link_026g.asm`, 472 bytes at
`.srp`+220h, after the upload code and the default server, 0x21D at the
most, and ending at +3F8h before the patches' mount at +400h; the first page
has no other gap that large). Exactly
`replay ` + 8 + ` ` + 32 + ` ` + 64 lower-case hex digits + ` ` + 1 to 10
digits starts `updater_skhid.exe` from the game exe's own folder (a fixed name;
the link is only its arguments: the command line `updater_skhid.exe <link>`)
with that folder as its working folder, through `CreateProcessW`. Any other
text does nothing. The updater checks the link again, downloads the replay
from its own site, checks it and starts a second game with `-match_replay=`
(`../../client/updater/README.md`). `../docs/notes/client_patch.md` section
3.27 has the details and how the game reads `-match_replay=` (a value in
quotes may hold spaces).

**Revisions.** Nothing a match computes: 11 to 14 play together. The
server sends a replay link only to a game of 14 or more (an older one would
open the text as a file, or ignore it).

Checked: `selftest_026g.py` check 29 (and check 15's layout of `.srp`'s first
page, also with the longest server address); `check_replay_link_026g.py`
runs the original and the build's callback on 16 good links, 83 others and
six refusals of Windows (the original opens all of them; the build starts the
updater for the good ones only); the byte comparison with revision 13
(Revision 14 above). **Not run:** a game.

### 30. One upgrade on several items (the next release's revision)

The owner's rule: one camouflage or decal of the stash is worn by any number
of items at once (later weapon attachments too). The client keeps an item's
upgrades as records of its own and shows one upgrade on several items as it
is: in each item's upgrade window, in a match, once in the stash
(`../docs/notes/items.md` §6). Only taking it off named no item: the upgrade
window's `drop_upgrade_item(item, upgrade)` sent `46 02 <kit> <upgrade>`, and
the answer `83 46 02 <upgrade>` (and `83 46 01`'s `detach_first`) took it off
the first item of the inventory that holds it.

**The patch.** Only in the builds with the late join: four sites call or jump
into `shared_upgrades_026g.asm` (181 bytes at `.srp`+700h, after the patches'
mount and before the pickup code):

- 0x29AAD5 (drop_upgrade_item's handler): `46 02 <kit> <upgrade> <item>`, the
  item the window shows;
- 0x275756 (`83 46 02`): reads `<upgrade> <item>`;
- 0x275589 (`83 46 01`, `detach_first`): the item the answer puts it on
  (it was in another slot of it);
- 0x27534D (`process_detach_upgrade`'s search): the item of that id instead of
  the first that holds the upgrade (0: the original's search).

Nothing is of the upgrade's kind: any upgrade, any slot. No change of
`lobby_menu.swf`. The server's rules are `session::v026g::items_rules`; it
reads only the new `46 02` and sends only the new `83 46 02`, so it needs a
game with this patch (`SRP_MIN_PATCH_REVISION`). Details:
`../docs/notes/client_patch.md` section 3.28.

**Revisions.** Nothing a match computes: a game with it and one without play
together. The release gives it its number.

Checked: `selftest_026g.py` check 31 (and check 15's layout of `.srp`'s
first page); `check_shared_upgrades_026g.py` runs the original's and the
build's drop handler and answers on made-up inventories (the original takes
the upgrade off the first item holding it, the build off the item named,
and no other); the byte comparison with the build of `main` (section 3.28:
197 bytes differ, all of them the patch's). **Not run:** a game.
### 31. A kit chosen before the match starts is played at once (the next release's revision)

The owner's wish (2026-10-17): a player may change kits while the match
loads, not only after a death. The rules the code and the tests follow are
`../docs/notes/kit-change-before-start.md`. In a match the stock game shows
the kits (`root.show_profiles_selector`) on the death screen alone, and a
kit chosen (0xDE, relayed as 0xF3) is only the place's next kit, taken at
the next spawn (`../docs/notes/match.md` section 23). Every game runs the
whole simulation, so a server alone cannot put a player into another kit:
each game must do it, at the same tick.

**The patch.** Only in the builds with the late join; `kit_change_026g.asm`,
319 bytes at `.srp`+EC0h (after the shell_32.dll check, before the late
join), four sites, nine nops at a fifth, and `warmup_look_026g.asm` and
`warmup_limits_026g.asm` at a sixth and a seventh (the camera before the
start, below):

- The respawn rule's tick (0x316820, its first three instructions) first
  goes over the places while the time rule's state is "waiting for players"
  or "countdown" (core+18FE4h is 1 or 2, the state the world holds), up to
  the end of the core's places (their buffer holds 20; past a match's places
  it holds what memory had, an earlier match's players among them). A place
  whose next kit is another than the kit in use, whose player is alive and
  in the world, and whose statistics record is all zero (no shot, hit, kill
  or other event, no damage taken from a player in this match), is
  respawned at once in the new kit by the rule's own two calls, as the tick
  does for a place it respawns: out of the world, then the spawn with a
  respawn point of the player's feet, its yaw and what is left of its
  invulnerability; with none left, one the spawn makes -1 (not
  invulnerable): a protection of 0 would leave the new kit's damage model
  with what an earlier life gave it, which a game that loaded a world since
  does not have (the world holds the kit in use's player alone). Same
  position and facing (the look up or down is level again, as at any
  spawn); no death, no respawn time, no ticket.
- The client's view of that spawn (0x2678E0 at 0x26794D) gave the player
  camera and the input's first person mode: the first test in a game had
  the player in first person and free to move during the countdown. It now
  gives the warmup's camera and input until play begins, by the state the
  network client keeps for the camera (+1F1C60h), exactly as the time
  rule's own change does (0x27B1C8).
- The hud: when the local player becomes alive (0x23B7DA) and at every
  update (0x23B7FC) a live player has the kits shown while the camera is the
  warmup's and hidden once it is play's. A pick (the `profile_changed`
  callback, 0x233F28) hid them and the hud's cursor with them, and the
  switch's own change of the local player showed them again, the cursor
  back at the centre: the second game test's "clicking on a new set resets
  cursor". The hiding after a pick is nine nops: the kits stay shown, the
  cursor where it is, for another pick, before the start and on the death
  screen alike, until the player becomes alive (in play they are then
  hidden as before).
- The camera before the start (2026-10-18, the owner: "once we added the
  ability to switch kits at start up, it is no longer possible to move the
  camera around"; of the first fix, which let every move turn it: "it
  should rotate when the left button is pressed, just like in the lobby",
  "and scrolling for putting the camera further, just like in the lobby").
  The kits show the hud's cursor, and the game world's input handler, which
  gets a mouse move before the player's input handler (priority 7 before
  10), moves the cursor and keeps the move while the cursor is shown
  (0x25D0E0), so the warmup camera, which the player's handler turns and
  moves by the wheel, stood still. The first ten bytes of 0x25D0E0 jump to
  `warmup_look_026g.asm` (184 bytes at `.srp`+D40h, after the weapon
  preview's draw; 12 bytes of state at `.srpd`+E20h). While the kits are
  shown and the player's handler is in the warmup mode (3, before play), as
  the lobby's character view (`lobby_camera`, 0x283D30):
  - plain moves are the cursor's; a left press that moves no more than 8
    units (|x| + |y|) is a click, the selector's;
  - past that, and at once with the lobby camera's own buttons (right, 5th,
    7th), it is a drag: the moves go to the player's handler and turn the
    camera, the cursor stays (the hud's pointer off the screen meanwhile,
    so a drag begun on a kit picks nothing) and is put back where it was at
    the first move after the release, as the lobby does;
  - the wheel goes on to the player's handler alone (no turn): nearer
    forward, further back, 0.12 a notch, the lobby's step.
  `warmup_limits_026g.asm` (101 bytes at `.srp`+A98h, after the seek code)
  has the end of a drag and, called from the warmup mode's store of the
  pitch (0x24225E, eight bytes), the lobby camera's limits: the pitch within
  60 degrees, the distance within 1.5 and 4.6 (the stock warmup had none,
  and starts at 1.0: it now starts at 1.5). On the death screen the cursor
  takes every move as before. The warmup mode gives the player's input no
  turn: nothing a match computes changes, and a game with it and one
  without play together.
  A button held from before the start is not the player's until it is let
  go (the owner, 2026-10-19: "players will shoot immediately once match
  starts"). The input world tells its handlers of a button still held at
  every frame (kind 2, 0x3B9D90); the game world's input handler takes the
  mouse's keys while the cursor is shown (0x25CF60), and the player's handler
  queues every kind it is told, which the play step takes as the weapon's
  action whatever the kind (0x23FF50, 0x242460): a drag still held when the
  kits went at the start fired the weapon at the next frame and once more at
  its release (and aimed with the right button; a pick held through a
  respawn did the same).
  The first ten bytes of 0x25CF60 jump to `warmup_keys_026g.asm` (88 bytes
  at `.srp`+9A8h, after the suicide key, up to the seek code; the buttons
  marked in a dword at `.srpd`+E30h): a button that goes down while the
  cursor is shown is marked; while the cursor is not shown a marked button's
  kind 2 and its release are taken there, and the release unmarks it. The
  owner, on the first writing, which gave the release on: "when mouse is
  released one shot still happens". The player's input only misses the held
  states and the release of a press it never had: nothing a match computes
  changes.

**Order.** In a tick of a build with the late join the respawn rule runs
first (tick list 0, its key from the core's counter), then the places, which
take the tick's kit choices (list 0, the late join's keys (place+1) << 16),
then the time rule (list 1): a choice is played at the next tick, a switch
at the latest in the tick whose time rule begins play, before that rule's
change, never after it; on the death screen a choice for the respawn's own
tick is the life after's. The camera follows the state of
the newest tick first played, which a rollback does not set back. The kit
choice a switch acts on is the one in the place's list at its tick, the
same relayed entries in every game. `../docs/notes/client_patch.md` section
3.29 has the proof.

**Revisions.** What a match computes changes from the first kit chosen by a
live player before the start: a game with this patch and one without part
there, so the release that brings it asks for its own revision
(`SRP_MIN_PATCH_REVISION`). The match server counts such choices for the
results (`PlayerResult::kit_changes`, a life more each for what the match is
taken to have used of a player's stacks, `session::v026g::autobuy`), and its
own bots pick a kit only once play has begun. Replays recorded before it in
which a live player chose a kit before the start play differently in a game
with it: the change is the `next` row of
`../crates/session/src/v026g/simulation_changes.tsv`, so they are refused from
the release that ships it on.

Checked: `selftest_026g.py` check 32 (and check 15's layout of `.srp`'s
first page); `check_kit_change_026g.py` runs the original's and the build's
tick start with the places' own tick and the game's own spawn, the view of a
kit change, the hud's update, the pick and a death screen's respawn on
made-up objects: the cases of the rules,
the ticks around the start (a choice for the last tick before play, for the
tick play begins in, for the first tick of play), the camera before play, in
play and after a rollback over the start, a late joiner, a match of six
places with an earlier match's entries past them, a new kit whose damage
model an earlier life left protected; the original never changes a live
player's kit; five broken builds fail it. **Run in a game
(2026-10-17):** the first build: the kit changed, the player was then in
first person and free to move during the countdown; with the view's fix
(d8acf39): the camera and the movement lock right, a click on a kit reset
the cursor; 3417c05 (two games): a switch before the start in place with
the warmup's camera, the cursor kept, re-picks, re-picks on the death
screen, the start's release. The camera before the start (check 32's two
sites, the lobby camera's buttons, step and limits;
`check_kit_change_026g.py`'s mouse moves through the input world's loop
and the warmup mode's step: plain moves, a click with a little movement, a
left drag, a right drag, the wheel, the wheel in a drag, the death screen,
a replay's cursor, no local player; the mouse's buttons through the
input world's loop and the game world's handler: a left or right drag held
into the start, a pick held through a respawn, a click let go before the
start, a press in play; nine broken builds fail it): its
first form, every move turning the camera, was run by the owner on
2026-10-18 ("not very good, it should rotate when the left button is
pressed"); **the drag, the wheel and the limits are not run in a game**.
**Not run in a game: this build**, which adds
the end of the places and the protection when none is left (a switch of a
place of the match plays as in 3417c05; with no protection left the new kit
is not invulnerable in either, and in the tick its protection ends it now
is not).

### 32. A weapon's upgrade window shows the weapon (the next release's revision)

The owner's decision (2026-10-17): a weapon's upgrade window (its one slot,
the scope, titled "Оптика" by the scope movie) shows the weapon in the
lobby's 3D view, so that the attached scope can be seen. The stock lobby
has one 3D subject, the character (`survarium::lobby_character`, lobby
ui+694h), which shows one kit of the account's profile and holds that
kit's weapon 1 (kit slot 7), or its weapon 2 (slot 10) when it has none.
The movie's `start_item_upgrade(item)` (0x29A870 -> 0x265DE0) aims the
lobby camera at the character's chest (look-at height 1.3, 0.8 for the
kit's legs armour, side angle 0.37, distance 1.5, the closest the camera
allows) and `exit_item_upgrade` (0x29A890 -> 0x265F10) aims it back. While
the window is open, the character's update gives its player the window's
mode (+F49Ch) at every frame, and the player is drawn for the decal
editor: in its bind pose (a T-pose) with its weapon put 10 m under it.
None of the movie's 112 callbacks shows an item on its own or moves the
camera.

**The patch.** Only in the builds with the late join;
`weapon_preview_026g.asm`, 431 bytes at `.srp`+2E50h (after the late join's
code, before `.srpd`), its state (three dwords) at 0xE00 of `.srpd`, and
`weapon_draw_026g.asm`, 32 bytes at `.srp`+D20h (after the forward effect's
scrolling, before the shell_32.dll check); seven sites:

- 0x265E73 (start_item_upgrade's call of the camera's setter 0x2845C0):
  when a kit of the account's profile holds the window's item as its
  weapon 1, or as its weapon 2 without a weapon 1, the character shows
  that kit (`setup_profile` 0x284B10 with that kit) and the camera looks at
  the weapon: height 1.05, distance 0.85, the side angle the original's
  (since patch 45, which both ends now jump to instead of the setter, the
  camera flies to the workbench and the weapon is drawn there: patch 45).
  A weapon no kit holds (only in the stash, or a weapon 2 behind a weapon
  1; 2026-10-21) is shown the same way in the hands of the kit chosen in
  the lobby, from a scratch copy of the account's profile in which it is
  that kit's weapon 1 (`weapon_stash_026g.asm` at `.srpw`+360h, which patch
  32's two finds call: client_patch.md section 3.30); the account's profile
  is never written. Armour gets the original's camera; armour the chosen kit
  does not wear is shown worn, from the same kind of scratch (patch 32's
  start, exit and setup_profile sites go through the stash code's entries
  first);
- 0x265F44 (exit_item_upgrade's call of the setter): after a weapon, the
  character shows the kit chosen in the lobby again (`setup_profile` with
  the profile's +4632h); the camera gets the original's values, a distance
  under 1.5 kept from a weapon's window raised to 1.5;
- 0x284B10 (`setup_profile`'s first six bytes, a jump): while a weapon is
  shown and the character has its upgrade window open (+D515h, which only
  the lobby's own character ever has), every call gets the weapon's kit,
  so the refresh that follows an attach or a detach (the server sends the
  inventory and the account) keeps the weapon in the hands;
- 0x284081, 0x28428C, 0x284316 (`movss xmmN,[0xA7AFA4]`, the camera tick's
  least distance 1.5 at the wheel, the step and the last clamp): a call and
  three nops; the least is 0.6 (0.3 since patch 45 round 5d) from a weapon's window until the camera is
  back at 1.49 after the close, 1.5 otherwise. The three base relocations
  of that address are disabled; the code finds its own address;
- 0x284A33 (the character's update, `mov [ecx+0F49Ch],al`: the player's
  decal pose): a call and a nop; 0 while the window shows its weapon, so
  the player keeps its lobby idle animation and the weapon in its hands;
  the window's mode otherwise.

The window's kit change is the 3D view's alone: the kit the lobby plays a
match with (+4632h) is not touched. No change of `lobby_menu.swf`.
`../docs/notes/client_patch.md` section 3.30 has the reading of the code.

**Revisions.** The lobby only, nothing a match computes: a game with it and
one without play together. The release gives it its number.

Checked: `selftest_026g.py` check 33 (and the late join's layout of
`.srp` and its relocation table); `check_weapon_preview_026g.py` runs the
original's and the build's start and close handlers (with the camera's own
setter, the decals, the scene and the input stubbed), `setup_profile`'s
entry, the tick's three clamp blocks and the decal pose's write on a
made-up lobby, as is and rebased: for armour, legs armour, a stash weapon, a weapon 2 behind a
weapon 1, a bad item index or kit, the build's camera, character, globals
and calls are the original's, at the start and the close; for a held
weapon (in the chosen kit or another, weapon 1 or a lone weapon 2) it
shows that kit and looks at it, and the close shows the chosen kit; the
clamps give the original's results and flags in 1,500 cases; the decal
pose is the window's mode as in the original, and 0 while a weapon is
shown. `check_weapon_stash_026g.py` runs the stash code with the game's
own profile and record ctors and copies: a stash weapon, a weapon 2 behind
a weapon 1 and one in no kit are the chosen kit's weapon 1 in the scratch
(a deep copy of the record, a new revision each time, allocated once),
the account's profile and inventory unwritten, and armour, an unknown
item, a profile with no inventory behind it, a full table and a failed
allocation give no kit. The byte comparison with the build of `main` 5fba57f: 514 bytes
differ, all of them the patch's (section 3.30). **Run in a game (2026-10-17):** the first
build (without the draw): the camera moved in, the character showed the
weapon's kit, but in a T-pose with no weapon (the decal pose). **Not run:**
this build; the camera's two values are first guesses.

### 33. The order of the archive reads is a strict weak ordering (the next release's revision)

A defect of the stock engine that patch 27 (the game mounts
`resources.db.patch_<n>` over `resources.db`) brought out: a lobby of the
scope round 4d crashed (2026-10-17, access violation at 0x10BCCE reading
0xA4) once its kit weapons' sounds were read from two archives at once.

**The stock code.** `hdd_manager::grab_sorted_queries` (0x10BE80) takes the
pending read queries into an array on its stack and sorts them with
std::sort (introsort 0x10BF70, final insertion sort 0x10C060), whose
partition and insertion (0x10C0B0, 0x10C280) run unguarded: they need the
predicate to be a strict weak ordering. The predicate,
`hdd_manager_sorting_predicate` (0x10BCC0; 0.21d's 0xCD023, the same code):
a null iterator first; the same parent (+158h): the priority (+2B8h)
descending; two reads of one archive (the same physical path): the file
offset; anything else: the parent, or the query's own address. Reads of one
archive go by offset, reads of two archives by address: three reads make a
cycle, and the sort then reads past the front of its array (the round 4d
dump: the 0 before a 58-slot buffer taken as a query). With `resources.db`
alone this could not happen between archives.

**The patch.** Only in the builds with the late join. The predicate's 0x1A0
bytes are `read_order_026g.asm` in place (the same entry and convention;
the body holds no address, nothing outside aims inside it, only the sort's
helpers call it): a strict lexicographic order, a null iterator first
(nulls by address), then the priority descending, reads from an archive
before others, then for archive reads the archive's path and the file
offset, for others the parent or the query. Reads of one archive keep
their order (within a priority, in file order); a batch of one archive
whose queries of different priorities share a parent sorts as before.
`../docs/notes/client_patch.md` section 3.31.

**Revisions.** Only the order in which files are read: nothing a match
computes, a game with it and one without play together. The release gives
it its number.

Checked: `selftest_026g.py` check 34; `check_read_order_026g.py` runs the
original's and the build's predicate with the game's own
`get_physical_path`, `strcmp_s` and `get_file_offs`, and the game's own
sort, as is and rebased: on random sets over two and three archives, loose
files and null iterators the build's predicate is a strict weak ordering
(the original's is not on most of them); on 400 random batches of 17 to 58
reads the sort with it compares only the array's queries and leaves them
sorted, where the original's leaves its array (on a fixed batch of 26 reads
of two archives it reads the 0 before the array, as in the dump); on
single-archive and loose-only sets in which different priorities share a
parent, the two answer alike for every pair. The byte comparison with the
build of `main` 8511083: 397 bytes differ, the PE checksum and the
predicate's. **Not run:** a game.

### 34. The commit_suicide key kills one's own player (the next release's revision)

The owner's wish (2026-10-17): a player can kill their own character in a
match, to respawn and pick another kit quickly. The game has the feature
but for one line: `commit_suicide` is game action 1Fh with the default key
K (action table entry 0xA74D20), a key bound to it reaches the input
handler's event buffer, and the match simulation kills a player whose input
has bit 24 (`base_player::process_quick_slots`, 0x2D8BC1: a hit on the
player's own head bone "brain", the attacker the player). The input builder
(`process_first_person_mode`, 0x241250) never asks for action 1Fh, so no
input ever had bit 24.

**The patch.** Only in the builds with the late join; the Rust patch
`suicide_key` (the framework's example, `../docs/notes/rust_patches.md`), a
`call` hook in the arena's block `patches.code` (until the framework, 40
bytes of NASM at `.srp`+980h). One site: the builder's last action call
(spot, `call 0x242460` at 0x242196) becomes a call of the generated entry,
which hands `suicide_key::on_spot` the call's typed arguments and an
`Original` of `action_present`. The handler asks `action_present` for action
1Fh and sets bit 24 when the key went down (one input, as spot), then does
the spot query the site wanted (`orig.call`) and returns its answer. K while
alive in a match: the player dies at the input's tick, in every game.

**Why the games agree.** Bit 24 is an ordinary input bit: the player's game
applies it at once, the server relays it as it relays every input, every
game applies it through the same code at the same tick. A game without the
patch cannot send it but plays it from the others, so no minimum revision is
needed for a match to agree, and the server must not take the bit out (the
sender has applied it already). What a match computes does not change: no
row in `simulation_changes.tsv`. The server's bots never send it.

**What it counts.** The game counts a kill whose killer is the victim as a
death and a suicide, no one's kill (`on_player_killed`, 0x2F4F38); Team
Deathmatch charges it a ticket; the score weighs a suicide 0; the respawn
time is a death's. No server rule is added. `../docs/notes/client_patch.md`
section 3.32 has the proof.

Checked: `selftest_026g.py` check 35 (and check 15's layout of `.srp`'s
first page); `cargo test` and `cargo clippy --all-targets` in `rust/` (i686);
`check_suicide_key_026g.py` runs the original's and the
build's last action call with the game's own event buffer code on made-up
handlers: K down sets bit 24 and nothing else, K repeated, released or held
from before does not, spot answers as in the original, nothing else of the
handler changes; the original never sets the bit. **Not run in a game**:
that the hit always kills (a helmet could take some of it), the respawn and
the kit pick after it.

### 35. A baked camouflage texture missing from the baker's list is baked again (the next release's revision)

A player's game stopped on 2026-10-17 while it loaded Rudnya with the fatal
assertion "Saved baked texture
user_data/streamed_textures/edge_researcher_03_legs_s3d.dds not found"
(check_loaded_baked_texture, 0x131B40; the dump's exe is revision 16). A
stock 0.26g defect: the code is the original's in every revision.

The camouflage/decal baker draws an item's textures with its camouflage
and decals once and saves them under user_data/streamed_textures; it keeps
a list of what it saved (path, CRC of the bytes, size, age, "a load is under
way"). A translate query that finds the path in the list loads the file;
check_loaded_baked_texture compares the CRC of the bytes loaded with the
first record of that path: the same, the file is used; another, the record
is **erased** and the query is made again (`result_requery`, "Texture %s is
corrupted!"), which bakes it anew. A record is made when the bake is done,
before the resources manager has written the file (the save is
asynchronous), and two characters wearing the same item bake one path twice
(two records). When more loads of a path are under way than it has records
and the bytes read are not the ones baked, the load after the last erase
finds no record and the game stopped. In the dump: no record of
`edge_researcher_03_legs_s3` (d, n, s), the list six records shorter than it
had been (as six erases leave it: two of each), and "Texture ..._s3s.dds is corrupted!" logged in the same
millisecond (`../docs/notes/client_patch.md` section 3.33).

**The patch.** Only in the builds with the late join: the `jnz` at 0x131C1E,
after the test of the assertion's "ignore" flag, becomes a `jmp` (one byte,
75h -> EBh) to the function's own end for that flag: `return false`. The
load is then made again like the one before it: the look-up finds nothing,
so the texture is baked. Nothing a match computes; a game with it and one
without play together.

Checked: `selftest_026g.py` check 36; `check_baked_texture_026g.py` runs the
original's and the build's look-up, push and check on a list where two
characters baked one texture and three loads read other bytes: the original
erases two records and stops at the assertion on the third load, the build
makes all three again and bakes it; a good load and one load of other bytes
give the original's result in both. Against the build of `main` without it,
the default build differs in the byte at file 0x12101E and the PE checksum
and in nothing else (compared byte by byte); `--no-late-join` gives the
revision 4 exe byte for byte as before. **Not run:** a game.

### 36. The memory arena "ai" is 4 MiB (the next release's revision)

A player's game stopped on 2026-10-17 at 14:24 UTC in a 20-player match
with the fatal "not enough memory for arena [ai]"
(`memory_doug_lea_allocator.cpp`, line 53; out_of_memory_with_crash
0xE4D70, `int3` at 0xE4EA5), on the cooker thread: weapon_core_cook's
query_weapon_states → the weapon's state machine (0x2DF780) →
ai::fsm::append_transition (0x38C970); three live dumps were read. A stock 0.26g limit that Skhid reaches: a match has one player object
for each usable kit, three a player since the kits of #148, and every
player object's weapons build their state machines in this arena.

The engine's memory arenas are registered by static initializers, each
with its size as a constant. The one of "ai" (0x1E8CCB:
`mov dword [esp+18h],40000h`, the name at 0x9FA4E0, then the registration
0xE21C0 into the arenas' list at [0xA808FC]) asks for 256 KiB; no option
or setting is read there, so nothing outside the exe can change it. The
arena (0xA967D8, a doug_lea allocator) is used by ai::fsm alone: 0x28 bytes
a transition, pop_state, generalized_action (`../docs/notes/client_patch.md`
section 3.34).

**The patch.** Only in the builds with the late join: the immediate becomes
400000h (4 MiB; one byte, file 0x1D80D1, 04h -> 40h). The other arenas
reserve about 1835 MiB together and the exe is large-address-aware, so the
3.75 MiB more is nothing to the address space. Nothing a match computes;
a game with it and one without play together.

Checked: `selftest_026g.py` check 37. Against the build of `main` 838cce1
without it, the default build (also with `--server=skhid.link:1234`, with
and without `--revision=`) differs in the byte at file 0x1D80D1 and the PE
checksum and in nothing else (compared byte by byte); `--no-late-join`,
`--cave=hash-mismatch` and `--cert-only` give the same exes as before.
**Not run:** a game.

### 37. Memory defaults match the launcher

(The multithreaded arena's half of this patch, at 0xE100F, was replaced by patch 129: the arena is
at least 1024 MiB, with or without `-mt_allocator`. The resource floor below is still this patch.)

When memory options are absent, the full client now defaults to a 768 MiB
multithreaded arena and a 768 MiB resource-memory floor, matching the existing
launcher and play scripts. Retail defaults were 376 MiB and 336 MiB respectively.
Explicit options retain their original behavior. The resource floor covers both
managed and unmanaged pools; the ordinary 2:1 split gives 512 MiB managed.

The 2026-10-18 map-loading report stopped while allocating 22,369,685 bytes for
`resources/textures/sky/cgskies_cloud.dds`. The dump reports 173,033,088 bytes
allocated out of 295,436,288 managed bytes. Native allocation requires one
contiguous block and does not compact the arena, so total free space alone does
not guarantee success. That pool is below the launcher's usual managed budget.
The reporter does not know the player's launch method, and the dump lacks the
heap and logs. This change closes the low-default launch path; it is not proof
that every cause of the reported intermittent failure has been eliminated.

Only two numeric immediates change: the default-only increment at 0xE100F
(16 MiB plus 752 MiB), and the resource floor at 0xE9985 (768 MiB before native
unit conversion). No allocator, eviction, timeout, texture, or simulation code
changes. Certificate-only and legacy builds without the late join retain the
retail defaults. No release revision is assigned here.

Validation: `check_memory_defaults_026g.py` executes the native default and
explicit/invalid option branches and a representative fragmented allocation.
The latter uses the report's byte counts with a synthetic block layout, since
the real blocks are absent from the dump. `selftest_026g.py` checks exact mutation
ranges and relocation safety. An isolated Wine/DXVK Mamayev Kurgan rain load
without either memory option rendered and produced verified server checkpoints;
the log reports 512 MiB managed and 256 MiB unmanaged.

Native 20-player comparisons on the same map found two budget failures:

| Startup settings | Retail defaults | Patched defaults |
| --- | --- | --- |
| Both memory options absent, no diagnostic cap | 3/3 failed with `not enough memory for arena [global mt allocator]` | 3/3 loaded and produced verified checkpoints |
| `-mt_allocator=768 -max_resources_size=422`, resource floor absent | 1/10 failed at `0x1068F7`, the reported managed-arena timeout site | 10/10 loaded and produced verified checkpoints |

The constrained failure requested 57,082,932 bytes for
`resources/projects/v021d_level_06/vegetation/suh_middle.veg`, with
134,967,552 allocated out of 295,043,072 managed bytes. It reproduces the
reported failure mechanism, not the exact sky-texture query or player history.
The native maximum-resource option clamps to at least the configured resource
floor, so the patched trials have 512 MiB managed instead of 281.375 MiB.
One uncapped retail run raised an access violation while reporting the
multithreaded-arena exhaustion; its log and dump comment preserve that failure.

The comparison exes differ only in the four bytes of the two default immediates.
Both use the existing 4 MiB AI arena patch and bypass disabled network-statistics
counters because the diagnostic direct connection omits the lobby profile.
They use the local ported-map resource archive and camera instrumentation, not
the player's unknown installation. The resource floor is a startup request;
the submitted pool size alone cannot establish the launch arguments. The native
single-region fallback at `0xE8891` through `0xE8BF3` can replace requested
256/512 MiB pools with smaller pools when address space is fragmented. The
instruction test supplies one synthetic 443,154,432-byte available region:
the native calculation and allocation calls produce 147,718,144 unmanaged and
295,436,288 managed bytes, exactly the reported managed size, despite a 768 MiB
request. This behavior is unchanged by the default patch; the test does not
establish that the player's address space had this layout.

With the smaller pool and one player, ten fresh-process loads and ten calls to
the native resource reload routine did not reproduce the failure. Memory use
settled after the second reload. That stress test does not exercise full
lobby-to-match transitions. The exact reported intermittent crash remains open.

### 38. Spotting: no cooldown, a battery's body spots it (the next release's revision)

The owner's decision (2026-10-19), on "battery marking sometimes works,
sometimes doesn't": no spot cooldown at all, and a hit on a battery's body
counts. The rules: `../docs/notes/spotting.md`.

A spot is input bit 28, set by the input builder when the spot key goes
down (0x2421A6; holding the key sends no more). Every game applies it in
`base_player::apply_new_input` (0x2D86E0): with the spotter's
`m_time_left_to_try_spot_in_ms` (+34Ch) at 0 it casts a 100 m ray from the
eye and walks the hits in order, spotting the first spottable one (group
800h) whose owner gives a player (an enemy: 10 s marked) or a geometry
whose first spottable says yes (a battery's use box
`!victory_item_collision!`); a hit that is walkable after a hittable one
ends the walk. Two faults made a spot of a battery fail:

- the wait was set to 3000 ms at every press, hit or miss (0x2D87C1): a
  miss, or a ray that met the battery's body, blocked the next press for
  3 s;
- the battery's rigid body (group 0A18h, 0x301CF5) is spottable and
  hittable, but its owner (victory_item_core+58h, vtable 0xA13EEC) returns
  neither a player nor a geometry: it spotted nothing, kept its hittable
  bit in the walk's mask, and the floor behind it then ended the walk
  before the use box.

**The patch.** Only in the builds with the late join. The wait's immediate
at 0x2D87C1 becomes 0 (two bytes): the field is 0 at every tick, so every
press spots, and every snapshot saves 0 (the countdown 0x2DAB44 keeps 0, a
spawn sets 0). And 0x2D8A0F, where the walk asks the owner for a geometry,
jumps to `spot_026g.asm` (50 bytes at `.srp`+7C0h, after the shared
upgrades' code, before the pickup code): for a battery's body owner it asks
the battery's spottable interface (+54h, vtable 0xA13EE0) and spots it as
the use box's path does (can_be_spotted_by 0x301CA0, set_spotted 0x301C40:
the spotter's team bit into +1A4h, event 4 to the match statistics) and
ends the walk; any other owner goes on as before.

**Pressing again.** A spot of a battery one's team already sees sets no
new bit and raises the statistics' event again, as the stock game did after
its 3 s; only the battery's first spotter gets the spot award, once. A spot
of an enemy marks them for 10 s again. A press is one ray; the identical
input of the next tick (the key held, the mouse still) is not applied again.

**Revisions.** It changes what a match computes (every game runs every
player's spot): a game with it and one without part at the first spot
(the wait, +34Ch, is saved with the player), so a server asks for the release's
revision, and `../crates/session/src/v026g/simulation_changes.tsv` has its
`next` row. `../docs/notes/client_patch.md` section 3.35 has the proof.

Checked: `selftest_026g.py` check 38 (and check 15's layout of `.srp`'s
first page); `check_spot_026g.py` runs the original's and the build's input
apply on made-up hits with the game's own spottable code: a miss and the
next press, one press held, a press every tick, a battery's body alone, the
body before the floor and the use box, the use box alone and first, the
other team's bit, a battery already spotted, a wall before it, an enemy, a
teammate (alone and before an enemy), a wall before an enemy, a spottable
hit with no owner behind it; the wait is 0 after every tick in the build.
Against the build of `main` 7cb1e45, the default build differs in the two
bytes at file 0x2C7BC7, the five of the hook at file 0x2C7E0F, the 50 bytes
of code at file 0xC4B1C0 and the PE checksum, and in nothing else (compared
byte by byte). **Not run in a game.**

### 39. The Tab list shows the places in the match, none whose player left (the next release's revision)

Seen since the rooms (#203): a player who left a running match (Leave
match) and came back into it as a new place had two rows in the others'
scoreboard, the old one grey. The owner (2026-10-19): "once they leave their
previous entry should be removed". The rules: `../docs/notes/tab-list-left-places.md`.

Every game of a match knows which places are in it: the server's 0xE9 and
0xEA (a leave by the player's own word, or a link silent for
`SRP_MATCH_CLIENT_TIMEOUT_SECONDS`) set and clear kd_stats_rule's `online`
of the place at the same tick in every game, the worlds carry it, and the
hud's state has it for every place. The stock hud made the scoreboard's
rows once for every roster place (and again after a late join's install)
and only greyed a place that was not in; no row was ever taken out.

**The patch.** Only in the builds with the late join; its code is in
`late_join_026g.asm` (`late_join_026g.section.bin` differs in its first
4096 bytes, the assembly; the C part is the same), three sites:

- the hud's initialize_match puts a place's row into the scoreboard only
  when the place is in the match (0x23537A calls `tab_row`, which appends
  it);
- while the list is shown, a change of the places in the match makes the
  three lists again, as a late join's install does (0x23B421 calls
  `tab_shown`; `lists_hook` ends that run too);
- the rows' refresh leaves the places not in the match alone (0x23B447..
  0x23B476 rewritten in place): no greying call for a place that left,
  which, by name, also greyed a player back under the same name.

A place that left has no row; one not in yet (loading at the start, a
newcomer being prepared) has none until it enters; a lost player is listed
until the server gives its place up and listed again if it comes back to
it. No row is greyed: a lost player greyed for the rooms' 90 s needs the
server to tell the games which places are away (`../docs/notes/client_patch.md`
section 3.36). The replay bar, the enemies' markers and the results screen
keep every place. Nothing a match computes: a game with it and one without
play together, and no server rule asks for it.

Checked: `selftest_026g.py` check 39; `check_tab_list_026g.py` runs the
build's and the original's rows with the game's own list code on made-up
huds (places leaving, entering, a late joiner, nobody, the list hidden, a
list made by the install, a player back under the same name);
`check_revision6_026g.py` and `check_late_join_026g.py` pass with it.
**Not run in a game.**

### 40. A model's LOD and screen factor at a wider field of view are the original's (the next release's revision)

The report: "with a high FOV some models disappear" (patch 22's setting).
The note with the rules and the table: `../docs/notes/fov_lod.md`.

Not the frustum: every culling frustum of the game is made from the
camera's real projection. The game measures a model by its size on the
screen, through the projection, with thresholds tuned at the stock 65
degrees (a zoom only narrows it):

- `static_render_model_instance::select_lod` (0x16EEC0): a static model
  whose `lod_switching.type` is 1 is drawn not at all (LOD 3) when half its
  box's larger NDC extent is under `param2`. In the retail `resources.db`,
  281 static models with LODs are of that type; 20 have a `param2` one sees
  (church_interior_details on Rudnya 0.2, Cologne's floor-vegetation corners
  0.15 and hoist 0.1, Mamayev Kurgan's base_a_mod_ 0.15 and base_b 0.07, a
  ladder 0.05, the Kamaz trucks 0.025, transformers 0.015, the UAZs, a
  flagpole and a ladder 0.01). On London (patch 14) 110 models are type 1
  with `param0` 0.2 to 0.9: at a wide angle a piece of a big room under
  that share of the screen falls to its LOD1, which leaves out whole
  surfaces (floors, bars, walls), the owner's "a third of the screen"; the
  correction of select_lod fixes it (`docs/notes/fov_lod.md`). Whether LOD 3
  really draws nothing is doubtful (a model there usually falls back to
  LOD 2 or 1, ibid.);
- `render_surface_instance::calculate_screen_factor` (0x158D80): the share
  of the screen times 100, for the shader LOD and the small casters dropped
  from the sun's and spot lights' shadows and rain occlusion.

A wider angle makes a model smaller on the screen: it lost detail and went
out sooner, at tan 32.5 / tan(F/2) of the distance (0.76 at 80, 0.53 at
100; a Kamaz side-on at 16:9 about 130 m at 65, 70 m at 100).

**The patch.** Only in the builds with the late join. `fov_projection`
(late_join_026g.asm) also keeps k = max(1, tan(A/2) / tan(65 z/2)) at +E50h
of the late join's state page, A the angle it passes (bit for bit patch
22's) and 65 z the stock angle at the same zoom: 1.0 at 65 and less and
through a full scope, 1.317 at 80, 1.871 at 100 unaimed. select_lod's
`mulss xmm0,[0x927A44]` (0.5, 0x16F2A4, 8 bytes) and the screen factor's
`fmul dword [0xA710D0]` (100, 0x1590AF, 6 bytes) become a call and nops to
`fov_lod_scale` and `fov_screen_scale` (late join +6E0h, +700h): the original
instruction, then the same by k when k is not 0 (the zeroed page before the
first projection), `ret`. The two relocations under them are disabled. At
65 and less every value is the original's bit for bit (x 1.0). At a wide
angle the game draws within a distance what 65 draws there, in a wider
view; k also reaches the shadow passes' LOD, a little more shadow detail.

**Revisions.** Rendering only: nothing a match computes reads a LOD or a
screen factor (collision and hits use the physics shapes), so it needs no
row in `../crates/session/src/v026g/simulation_changes.tsv`, and games with
and without it play together. `../docs/notes/client_patch.md` section 3.37
has the proof.

Checked: `selftest_026g.py` check 40 (and checks 15 and 23);
`check_fov_lod_026g.py` runs the projection at 50 to 100 and five zooms (k
is exactly 1 at 65 and less and through a scope), the game's select_lod on
a Kamaz-sized box (out at 113.7 m at 65 in the original, and at every
setting in the build; with k zeroed, 87.4 m at 80 and 62.5 m at 100) and
its screen factor (the original's at 20, 60 and 150 m). Against the build of
`main` bee9dc3, the default build differs in the two sites (file 0x15E6A4,
0x1484AF), two relocation entries (0xB71E47, 0xB728AD), fov_projection's
code (0xC4BC60..0xC4BCED), the two scales (0xC4C0E0..0xC4C115) and the PE
checksum, and in nothing else (compared byte by byte). **Not run in a game.**

### 43. The player's own row in the Tab list is gold (the next release's revision)

The owner (2026-10-20): "when pressing tab in game, your own character
should be gold", "just like when you kill or get killed in a kill list top
right". The rule: `../docs/notes/tab-list-left-places.md`.

The colour is already in the hud movie (`flash_movies/hud.swf`, revision
22's): the kill list (`CombatLogItem`) colours a name by its team code, 2
being the player's own (`game_world_ui::on_player_killed` 0x237C70 sends 2
when the place is the player's), with `Colors.PLAYER`; the Tab list's rows
(`PlayerListRenderer.updateData`) give the row marked `isLocal` the same
`Colors.PLAYER`. It is `Colors.YELLOW`, 0xF1E545, the lobby's colour for
the player too. `PlayerList` marks the row whose name is the one
`root.set_local_player` gave. In a match only `game_world::on_activate`
(0x1F9340) gives it, the name made as the rows' names are ("[clan] name",
or the name), and only while the journal records (the journal's flag
0xA8394C and its use, 1). Patch 14 (revision 4) turned the journal off by
default, so since then no hud has known its player's name and no row was
gold.

**The patch.** In every full build (with and without the late join, and
`--cave=hash-mismatch`), as patch 14's default is, 0x1F9478 `test eax,eax`
(`85 C0`) becomes `jmp short 0x1F9487` (`EB 0D`): past the journal's two
tests, the name is given whatever the journal does. Two bytes; no address
and no base relocation under them, nothing jumps into them. The movie is
not changed.

Rendering only: the hud's lists (and its chat, which keeps the name too).
Nothing a match computes: no row in
`../crates/session/src/v026g/simulation_changes.tsv`; games with and
without it play together. `../docs/notes/client_patch.md` section 3.40.

Checked: `selftest_026g.py` check 43; `check_tab_self_026g.py` runs
on_activate's end (0x1F9395..0x1F949D) with the game's own network client
(vtable 0x9FFB14: +20h, lobby_client), string code and memcpy on a
made-up world, for the builds with and without the late join and over
on_hash_mismatch: with the journal
off the original gives no name and the build "[clan] name" (or the name);
recording, both the same; played back, the build alone; when the network client's +20h
says no, neither. Against the build of `main` b97133d (revision 25's exe,
`12006dd9…a8b4`) the default build differs in file 0x1E8878..0x1E8879 and
the PE checksum, and in nothing else (compared byte by byte). **Not run in
a game.**

### 44. A weapon wears the camouflage its item holds (the next release's revision)

The owner's request: the armour camouflages on the regular weapons, painted where the premium
weapons are painted. The rules, the data and the masks: `../docs/notes/weapon-camo.md`,
`../scripts/weapon-camo/`.

weapon_cook::on_weapon_subresources_ready (0x24ACF0), when the weapon's model is loaded and before
it is given to the weapon (0x243A30), calls `weapon_ready` (`.srpw`+0) in place of `lea
eax,[esp+20h] / push eax` (0x24B0D2, five bytes, no address and no relocation under them). With a
non-empty `data/camouflage` text in the weapon's merged config (a camouflage upgrade puts it
there when the config has a `data` table), an `object/model` text and a model with a render
instance, it asks for one class-6Ch bake for each of the instance's surfaces (at most 16; 8 until
0.69d0's bodies, four of which have more), as the
lobby's decal editor (0x2641A0) asks for one: a camouflage_decal_cook_parameters from the game's
allocator with the camouflage's diffuse and `_smap` names (not its `_nmap`, a cloth's weave: the
weapon keeps its own relief, and the Rust patch `weapon_camo` at the baker's 0x12E124 makes a name
left empty no layer on a weapon, where the game would take the surface's own `<diffuse>_camo...`;
2026-11-11, client_patch.md section 3.41), the identity as the
camouflage's matrix, the render instance (one reference more), the surface's index, the scale
(`data/camo_scale`, else 4.0), and the baked files' name: `srpw1_<camouflage>_<model>_<surface>`
and the decals' parts until 2026-11-12, now `srpw1_` and 16 hex digits that the Rust patch
weapon_camo writes (entry `weapon_camo.bake_name`, through the dword `bake_name` the build fills):
the FNV-1a 64 of the model, the surface, the scale and, of each layer that has a texture, its matrix
and texture names (a layer with none gives a word 0: its matrix is never written, the allocator's
leftovers, and made the name of one weapon differ from bake to bake until #1740's fix). The
old name, a camouflage, a model and two decals, made a path longer than Windows' 260 characters with
a long Documents folder; the file was not made and the game stopped at an assertion. A surface it
does not name is not baked; a build without the arena bakes no weapon; its callback lets go of the reference and frees the parameters. The baker
refuses a camouflage on a surface whose diffuse has no `_aoac` texture (it stays plain; a decal's
fresnel and relief, which have no camouflage layer, are still baked there). Every register and the
flags are kept, eax as the original's `lea` leaves it. Since patch 47 the camouflage's lookup and
its names are patch 47's lookup and fill (`-DDECALS`), which add the weapon's decals: a
weapon with decals and no camouflage is baked too.

`.srpw` is a section of its own (code, three pages: patch 44's 739 bytes, the stash's and patch
45's on the first, patch 47's on the second and patch 48's on the third; raw bytes after `.srpc`'s,
the Authenticode blob moved behind them, SizeOfImage and SizeOfCode grown), at 0xA42A000, the page
after `.srpc` (patch 46's death camera, the page after `.srpd`): `.srp`'s two pages are full. It is
the last section. In the builds with the late join only.

Rendering only: no row in `../crates/session/src/v026g/simulation_changes.tsv`; games with and
without it play together (without it the weapon is plain). `../docs/notes/client_patch.md`
section 3.41.

Checked: `selftest_026g.py` check 44 (the function's frame and the site in the original, the
call, the code's calls into the game, nothing aiming inside the site, no relocation, `.srpw`'s
section entry and the headers); `check_weapon_camo_026g.py` (Unicorn, the cases in its header).
Run in a game on 2026-10-20 (a local server, an AK-12 and an Uzi with the City camouflage in
slot 2): both baked and the lobby's character showed them. **Not run in a match.**

### 45. A weapon's upgrade window shows the weapon above the workbench (the next release's revision)

The owner's request (2026-10-21): "instead of focusing on players the camera would flow to the
working table and the 3d model of the weapon would have been there", "that would allow you to
rotate it", "with weapon in the air". Patch 32 still decides which weapon is shown and has the
lobby's character hold it (a kit's weapon, or a stash weapon in the chosen kit's hands from a
scratch profile), with its scope and camouflage; patch 45 draws that held weapon on its own above
the workbench by the lobby's right wall and flies the camera there.

`weapon_table_026g.asm` at `.srpw`+800h (+6B0h since round 5d; 812 bytes in round 1, 1 488 in round 2 below; after the stash code), its state (40 bytes, then 48h)
at `.srpd`+F00h; it begins with four `jmp near` (its entries; a fifth, `left`, in round 2; a sixth, `ray`, in round 5c):

- **camera** (+0): patch 32's start_cam and exit_cam end with `jmp camera` instead of `jmp
  2845C0h` (the lobby camera's setter; `-DCAMERA` of `weapon_preview_026g.asm`, which without it
  assembles to the old bytes). With patch 32's mode 1 (a weapon shown) the table goes on: the
  camera's point is to fly to BENCH (4.25, 1.30, 3.05), its yaw to -pi/2 (the nearest turn of it
  to the camera's yaw: it looks along +x, at the wall), its pitch to -0.25 (a little above); the
  height 1.30 and the distance 1.2 go to the setter in place of patch 32's 1.05 and 0.85; the
  camera's yaw and pitch are kept (once, not again for a window over a weapon's) and the weapon's
  turn starts at 0. Mode 0 with the table on (the close, or an armour's window over a weapon's)
  puts it off: the point flies back to the origin, the yaw and pitch to the ones kept. Then the
  setter, every register but xmm0 and xmm1 the caller's.
- **tick** (+5): the camera's tick, `movss xmm0,[ebx+0C8h]` at 0x284020 (8 bytes, every tick
  passes it; ebx = camera+4, the frame's time at [esp+10h]) is `call tick` and 3 nops. While the
  table is on, the drag's moves of the frame (+CCh yaw, +D0h pitch) turn the weapon (its spin, and
  its tilt within +-1.2) and are taken from the camera. While the camera is the table's, its point
  x and z, yaw and pitch move 5 * dt of the way to their targets each tick (the height, the
  distance and the side angle by the camera's own steps); off and back within 0.001 of each, they
  are set to them and the camera is the stock one again. Every register but xmm0 (the original's
  load) kept.
- **cull** (+0Ah): player::mt_draw's `cmp byte [ebp-1],0 / jne 247592h` at 0x247576 (6 bytes) is
  `call cull` and a nop: the table's player takes the draw path even when its model was not seen
  last frame (the camera looks away from it), so that its held item is drawn.
- **matrix** (+0Fh): mt_draw's `cmp byte [ebx+0F49Ch],0 / je 2477C2h` at 0x24778F (9 bytes) is
  `call matrix` and 4 nops: for the table's player the held item is drawn (weapon::draw, its
  vtable+48h, which places the model, its locators and the scope) with the bench's transform,
  built in the decal pose's buffer [ebp-0E8h]: rotY(spin) * rotZ(tilt), the point 0.18 m along -z
  of the model (a rifle's middle; its grip is at the origin) at BENCH. Else the decal pose's or the
  hand's, as the original.

The table's player is the one mt_draw draws for lobby_character's update (its return address
0x284A83), whose character (the update's ebx, which mt_draw's prologue keeps at [ebp-0F0h]) has it
at +D2B8h and its upgrade window open (+D515h, only the lobby's own character), while the table is
on. Every other player, every other time: the original's code, byte for byte. No base relocation
is under a site and no branch aims inside one; the code holds no absolute address (its state by
call/pop, the return address it looks for from it).

Round 2 (2026-10-21, after the owner's game run; 1 488 bytes, state 48h bytes):

- **The middle.** The weapon turns about its middle and the middle is at BENCH: the model's box
  (render_model+108h, rotY(π) of the mesh, as the engine turns it) through bone 1's (`offset`)
  inverse bind (+140h of the skeleton render model) and its pose of the frame (mt_draw's
  [ebp−0Ch]), found from the held weapon (+1810h → +108h, vtable 0x9F0F24 checked → +62B4h).
  A default ±1 box, a missing piece or not a weapon: (0, 0, 0.2) of the model. The first round
  put (0, 0, −0.18) there, which was the stock's end (the box's frame is not the mesh's).
- **The weapon first.** The camera holds at the window's start (its three steps' speeds 0) until
  the weapon is drawn at the bench, which waits for the character's new player (+D2C4h −1,
  +D2C8h 0; the held item stays in the hand until then), at most 2 s; then it flies.
- **The left button** (`left`, +14h; 0x283D81 `test byte [eax+0Ch],52h / setne al`, 7 bytes, is
  `call left` and 2 nops): at the bench a left-button drag turns the weapon too, when its press
  is off the movie (the lobby menu's is_mouse_over_ui, asked once at the press's first move):
  a press on a control or on an item being dragged (a camouflage, a scope) does not, until it is
  let go. Buttons 52h as before.
- **The light** is data, not this patch: `../scripts/content-edit/lobby-scene-2.json` (it replaced lobby-bench-light-1).

Round 3 (2026-10-21; 1 798 bytes, state 90h bytes):

- **The middle, for every weapon.** The box's centre is taken with its x 0 (a box holds parts
  parked beside the gun: the VSS's, SR-3M's and Val's second magazine 28 cm, the SKS's stripper
  clip 35 cm), and the 26 weapons that leaves more than 1 cm off (a default box: the AK-74U, Vepr,
  TOZ-34, IZh-27, AKMN, A-545, TOZ-122 and their premiums; the Magnum, RPD, Mosin, Winchester,
  MP-153, Remington 700, Benelli, Saiga, 9A-91, Valmet, SOK-94) have their middle in a table by
  items_dict id: round 3b (after the crash on the VSS: round 3 read weapon+25Ch, not a pointer for a
  held weapon) takes it from the record the character's player was built from, inside the
  character (its current copy +D2B4h, kit +D2B5h, slot 7 or 10, the record's +4), every index
  checked, else the box's way. Round 3c: the table holds the middles in the bind space and they go
  through bone 1's pose of the frame as the box's (the Vepr's `preview` animation puts its body
  7 cm from where its 3rd-view idle does). Every weapon of the data is within
  1 cm (it was up to 16.5 cm): client_patch.md section 3.42 has the table.
- **No empty bench on a refresh.** Once the bench showed a weapon, a rebuild (a scope or a
  camouflage put on) keeps the current player's weapon there until the new player's comes. The
  new weapon still shows plain until its camouflage bake lands (the old player is let go when the
  new one comes in, on_player_ready: not reachable).
- **The interface for other patches:** the transform the weapon is drawn with at the bench (16
  floats, rows, v * M) at `.srpd`+F50h (the state's +50h, `WEAPON_TABLE_MATRIX_OFFSET`), a u32
  stamp +1 each frame at +48h (`WEAPON_TABLE_STAMP_OFFSET`); valid while the state's +0 and +28h
  are 1.

What it leaves alone: what patch 32 shows and builds (the kit, the scratch profile, the
character's pose and the decal pose, the least distance 0.6 while a weapon's window is open), the
wheel (it moves the camera nearer or further, 0.6 to 4.6), armour windows, the squad panels, a
match. Rendering and the lobby only: no row in
`../crates/session/src/v026g/simulation_changes.tsv`. `../docs/notes/client_patch.md` section 3.42.

Checked: `selftest_026g.py` check 45 (the four sites in the original and the build, nothing
aiming inside them, no relocation; the tick's frame and adds, the camera's point written by its
constructor alone, the character at the origin, mt_draw's caller and prologue and its decal
buffer; the code's branches) and check 33 (patch 32's two jumps to it); `check_weapon_table_026g.py`
(Unicorn, the cases in its header: 32 checks, as is and rebased) and `check_weapon_preview_026g.py`
(patch 32's cases with patch 45's camera). Round 1 (e93fb6f0) run in a game by the owner (the camera at the
bench, the weapon there); **round 2 not run in a game**.

Round 4 (2026-10-23, the owner on main + #312: "i can press attachments and then quickly esc, what
happens is that the weapon I was trying to attach too, is now in my hands, even though in inventory
I have a different weapon"): a window closed while its player is still being made left that player
in the hands. setup_profile's early return (what is asked is the shown copy) does not look at the
player being made; patch 32's scratch keeps the chosen kit's id with a revision of its own, so the
close's call for the account's kit returned early and the window's player came after it. On live
too (revisions 28 and 29 have the same code), for a weapon no kit holds and for armour the chosen
kit does not wear. Fixed by patch 48's `early` (below): the close waits for that player and the
account's is made right after it. `../docs/notes/client_patch.md` section 3.42, round 4.

Round 5 (2026-10-23, the owner: "yes, let's", to the camera flying at once instead of waiting about
200 ms for the window's player): no hold. The camera flies to the bench from the window's first
tick; the weapon appears above the bench when its player is made (until then the held item takes
the decal pose's transform, 10 m under the floor: neither in the hand nor at the bench). A refresh
keeps the bench's weapon as before; the close, the drag and the left button (with the table on)
are unchanged. Section 3.42, round 5.

Round 5b (2026-10-23, the owner: "the camera jumps a bit at the end of the transition"): the
camera's own side angle, height and distance steps moved at the setter's constant speeds and
stopped dead at 0.9 s while the point, yaw and pitch still glided, which then snapped 2 mm onto
their targets at 1.6 s. Now a flight sets those steps' speeds to 5 × the way left each tick, so all
seven ease out together, and the point, yaw and pitch land exactly (a least speed of 0.01 a second)
instead of snapping (round 5c moves the three itself). The bench and the wheel are unchanged; the close flies back the same way.
1 994 bytes. `check_weapon_table_026g.py` 42 checks (every tick's move no more than the one
before, no sudden stop, no snap, there and back). Section 3.42, round 5b.

Round 5c (2026-10-23, the owner: "same jump", and a per-frame camera log from a debug build): the
jump was the camera's own collision ray (0x284309 -> 0x2844D0). It runs from the camera's point back
to the eye and, at a hit, cuts the distance, which is then clamped to 0.6. The frame the window's
player was made, something it brings near the bench came into the ray's way: the distance went
1.34 -> 0.60 and the eye 0.80 m in one frame, then rested at 1.09 instead of 1.2. Now, while the
camera is the table's (flying there, at the bench, flying back), no ray is cast (a sixth entry, `ray`,
+19h). The flight also moves the camera's own side angle, height and distance itself, so the bench's
distance is exactly 1.2. 1 870 bytes. `check_weapon_table_026g.py` 44 checks (a ray hit at 0.6
from READY on changes nothing). Section 3.42, round 5c.

Round 5d (2026-10-23, the owner: "a bit too far", "off center to the right", "front and center",
"maybe we should not have fov affect weapon preview in lobby under bench?", "just like we did with
scopes").
- **Field of view.** The bench's view is at the original's 65 degrees whatever uro_fov: the camera's
  zoom (camera+94h, which patch 22's projection takes, as a scope's) glides over the flight to
  (uro_fov + 130) / (4 uro_fov − 65) and back to 1 at the close.
- **Centre.** The weapon's middle sits at the middle of the screen's part left of the upgrade window
  (0.270 of the width at 16:9 and 16:10, 0.329 at 21:9, from the lobby movie's layout), by a look-at
  point beside BENCH; the side angle is 0.
- **Distance.** As near as keeps its ends on the screen at any spin, for the weapon's own length
  (its render box): a rifle about 63% of that part at 16:9, a pistol at the 0.3 m least (patch 32's
  NEAR_MIN, was 0.6).
- **Ultra-wide screens.** Also as far as keeps the tilted ends 2% from the top and the bottom (it binds
  beyond 16:10).
- **A window over a weapon's.** The old weapon drawn through the rebuild is not measured; the new one
  is framed for itself.
- **Room.** 2 266 bytes, now at `.srpw`+6B0h. `check_weapon_table_026g.py` 48 checks. Section 3.42,
  round 5d.

Round 5e (2026-10-23, the owner: "a bit too much to the left"; the wheel "is not focused on the center
of the weapon").
- **Place.** The weapon's middle sits FRAME_SHIFT (365 lobby-movie units) left of the screen's middle:
  0.310 of the width at 16:9 and 16:10, 0.359 at 21:9, a little right of the middle of the part between
  the Squad strip and the upgrade window. Its ends stay 2% clear of the screen's edge, the window's edge,
  the top and the bottom at any spin.
- **Wheel.** The camera looks at the weapon's middle and a side angle places it, so the wheel zooms into
  the weapon: its middle stays put. The wheel's range is 0.3 m to max(1.25 d, d + 0.5 m) of the framed
  distance d; the close flies back from wherever it left the camera.
- **The review's fix.** While the flight eases, the wheel's far clamp leaves the distance to the glide:
  no snap when the weapon gets framed.
- **Room.** 2 382 bytes. `check_weapon_table_026g.py` 52 checks. Section 3.42, round 5e.

Round 6 (2026-10-29, the lobby scenes: each scene the player picks has its own table;
`../docs/notes/lobby-scenes.md`).
- **The spot from the scene.** The weapon's spot and the camera's view of it are no longer in the
  code. When a weapon's window opens, `camera` reads them from the lobby's project config:
  `srp_lobby/weapon` (a float3) and `srp_lobby/weapon_view` (radians). The path is the lobby menu, its
  project (+114h), `[[project+17Ch]+108h]`, as the engine reads `camera/position`. Each key goes
  through has_key 0xF6C00 before child 0xF6B10, and each type is checked. The classic lobby's values
  (4.25, 1.30, 3.05) and -pi/2 are data now: the content edit `lobby-scenes-1.json`.
- **No spot.** Without a full and well-typed `srp_lobby` the window is treated as an armour's: the
  stock camera, the weapon in the hands.
- **Any wall.** The bench's transform is turned about the vertical by R = weapon_view + pi/2 (rows
  rotY(spin) rotZ(tilt) rotY(R)), so the weapon lies across the camera's view. R 0 (the classic)
  skips the turn: its transform is bit for bit 5e's.
- **State.** 0xBC bytes: +A0h the spot (x, y, z, 1), +B0h the view, +B4h/+B8h cos R and sin R.
  They are written before TABLE is set.
- **Room.** 2 779 bytes, past `.srpw`'s first page. Patch 47's code moves to `.srpw`+1200h and its
  state to `.srpd`+FC0h.
- **Checked:** `check_weapon_table_026g.py` 56 checks. Its lobby menu has a project with a real
  binary config. New cases: four other spots and views, and eight refusals.

Round 7 (2026-10-30, the lobby audit; `../docs/notes/lobby-scenes.md`, "The camera flight").
- **The flight in Rust.** The camera's flight there and back is the Rust patch `weapon_flight`
  (`rust/patches/src/weapon_flight.rs`, one lohook at `lobby_camera.view`, 0x2840F2: the tick
  with its yaw and pitch final): the eye on a straight line between the two eyes (over a
  character's head where it comes within 0.9 m of one), the yaw, pitch,
  distance, side angle and zoom with it, one smoothstep over 0.45 s; back, to the stock camera's
  eye (the wheel's target cut by the camera's own ray there, `engine_lobby_camera_ray`), a tick
  held with no ray, then the stock camera from there. Until round 6 the NASM's glide went back
  to the wheel's target with no ray, out of a small room, and the stock ray snapped it back
  (up to 3.1 m).
- **The interface.** Patch 45's state: the NASM writes TABLE, the targets and REQUEST (+2Ch, +1 a
  request; EASE until round 6); the flight writes FLIGHT (+4: 0 stock, 1 moving, 2 resting; FLY
  until round 6), which the NASM's camera, tick and ray read. The NASM's glide is gone (2 515
  bytes); its ray clamps the wheel's target only.
- **Checked:** `cargo test` (the flight's machine), `check_weapon_table_026g.py` 29 checks with the
  game's tick (as is only: the flight is the arena's), the close in a room with no snap;
  selftest checks 45 and `test_weapon_flight`.
- **The captures' sweep** (`camera_sweep.rs`, diagnostics builds only, `--ragdoll-trace`, with
  `srp_camera_sweep.txt` in the user data folder): the camera at a script's poses, the squad's
  characters the account's own (`squad`), the scene without anyone in it (`empty`: the lobby's
  three characters drop their players, 0x284AA0), for static captures of every lobby.

### 46. On the death screen a drag turns the camera; the wheel does nothing (the next release's revision)

The owner (2026-10-21): "when player dies they can still move camera
around, with holding a mouse button? Scroll shouldn't work though". The
rules: `../docs/notes/death-camera.md`.

**The death screen today.** A death leaves the player's input handler in
the first person mode (`player::on_player_death` 0x1F28E0 changes no mode;
only the network clients' spectate and replay paths switch to 4 or 2):
`player::update_camera` (0x1F3480) gives the view's update (0x2422B0) the
eyes' transform (player+44Ch), which modes 0 and 4 copy as they are, so
the camera is the corpse's eyes and does not move. The hud shows the kits
and the cursor (0x2383B0) until the respawn (8 s in every mode's options),
so the game world's input handler (priority 7) takes every mouse move and
the wheel and answers 1: the player's handler (priority 10) gets none, and
in the first person mode it would not use the wheel anyway (only the
third-person and warmup steps add it to the distance). The game builds and
sends the local player's input only while it is alive (game_world::tick,
`cmp byte [eax+33Ch],0` at 0x1F7883): a dead player sends nothing.

**The patch** (builds with the late join; `death_camera_026g.asm`, 860
bytes, in a section of its own, `.srpc`, on the page after the late join's
state page, 0xA429000; its state, a yaw and a pitch, 8 bytes at the late
join's state page +E60h):

- `WARMUP_LOOK_HOOK`'s jump (the first ten bytes of the game world's
  on_mouse_move, 0x25D0E0) goes to `death_look` (`.srpc`+0) instead of
  patch 31's warmup_look. While the kits are shown (hud+2DFh), the player's
  handler is in the first person mode (+358h = 0) and the local player
  (game+53ACh, +4) is dead (+33Ch = 0): a mouse button held is a drag as
  patch 31's (its state and its drag_end: the lobby's buttons, right, 5th
  and 7th, at once; the left one past 8 units, so a click stays the kits';
  the hud's pointer off the screen during it, back where it began at the
  release). A drag's move turns the yaw by x and the pitch by y at the
  player's look's step (the option sensitivity, 0xA74AEC, x 0.1 x pi/180; the
  pitch also x height / width x 0.9549 (since patch 112 16:9's 0.5625 at
  every window while "Lock vertical sensitivity" is ticked; unticked the
  yaw's step at the vertical sensitivity), and inverted by
  mouse_invertion, 0x1F1D9D3), within 70 degrees to either side, 60 up and
  40 down (relative to the head, below), and is taken (1):
  neither the cursor's nor the player's handler's. The wheel in a drag is
  taken with it and changes nothing. Without a button the move, the wheel's
  too, goes on through warmup_look to the original: the cursor's. Every
  other move goes on to warmup_look as before.
- update_camera's `call 0x2422B0` (0x1F364B, `DEATH_VIEW_HOOK`) calls
  `death_view` (`.srpc`+200h): while that player is dead, the handler in
  the first person mode, the kits shown and the turn not 0, it runs the
  update's own third-person step (0x2422DE, after the update's own start)
  on the identity with the turn's yaw and pitch and the distance 0 (the
  handler's warmup yaw, pitch and distance, +34Ch, +350h, +354h, borrowed
  and put back): the turn L, the yaw about up and then the pitch about the
  turned right. The view is then L times the eyes' transform (each of L's
  rows x E.i + y E.j + z E.k), at the eyes' place: the look turned about the
  head's own up and right. A live player gets the original update and the
  turn is cleared.

**Relative to the head** (the owner, after the first game test,
2026-10-21: "the way the angle is set should be different for different
death poses, I think, sometimes you can see inside of models", then "Can
we maybe still orbit around eyes but take a pose into consideration?").
The first build turned the view about the world's up: with the head rolled
or lying on its side that swung the look into the corpse's own torso. The
eyes' transform (player+44Ch) is the head's own, every frame: base_player's
character head transform, the head bone's matrix times the body's
(`animation::calculated_head_matrix`, 0.10b; the use ray of
detect_usable_object starts at its place +47Ch along its forward +46Ch).
Turning by it and keeping the turn within 70 degrees either side, 60 up
and 40 down of the face's forward keeps the look in front of the face
whatever the pose, with no table of poses (the numbers to be tuned in the
game). The head itself is not drawn for the local player in the first
person mode (mt_draw gives set_head_visibility 0x1F37A0 a 0 every frame,
dead too: models 0, 5, 6, 7 hidden), so the eyes never see the face from
inside; the eye point is not moved. Not an orbit (the owner's call).

Camera only: the moves of a drag never reach the player's input handler,
and a dead player sends no input anyway. Nothing a match computes: no row
in `../crates/session/src/v026g/simulation_changes.tsv`; games with and
without it play together, replays are unchanged. A death before the start
(the warmup mode) keeps patch 31's orbit and wheel; spectators and replays
(another mode, no kits) are the original's. `../docs/notes/client_patch.md`
section 3.43.

Checked: `selftest_026g.py` check 46 (the site, the view's update and its
step, the mode a death leaves, the input a dead player does not send, the
handler's world, game, client and local player, the window's size and the
look's step as the game has them; the code's exits, calls, absolute
operands and returns) and the layout checks of check 15 (ten sections,
`.srpc` last); check 32 sees the mouse move's jump go to death_look.
`check_death_camera_026g.py` (Unicorn) runs mouse moves through the input
world's loop (the death screen's moves, wheel, click, right and left drags,
an inverted and a slow mouse, the pitch's and the yaw's limits; a live player, a
spectator, third person, no local player, a death before the start, the
kits hidden) and the view's update on a made-up rolled and tilted eye
transform (the build's view bit for bit the original's step on the identity
times the eyes' rows, float32 in the build's order; the look in the head's
frame the turn's alone; the warmup fields put back; a live player's turn
cleared): 122 runs, eight broken builds fail. `check_late_join_026g.py`, `check_kit_change_026g.py`
and `check_weapon_preview_026g.py` now find `.srp` and `.srpd` by their
names (`.srpc` is the last section); every `check_*_026g.py` passes.
Against the build of `main` ecb9916 the default build differs in the
headers, the two sites and the new section's 1 024 bytes (the certificate
moved behind them). **Not run in a game.**

### 47. A weapon wears a decal, placed on it above the workbench (the next release's revision)

The owner's request (2026-10-21): "implement and allow put two decals on weapons"; then the server gives a weapon one decal slot (0): the client keeps three upgrade records an item, and a scoped weapon holds its scope and camouflage besides (the owner, 2026-10-21: "let's remove one decal instead for now"); the code bakes up to two, as written. The rules and
the data: `../docs/notes/weapon-camo.md`, `../scripts/content-edit/weapon-decals-1.json` (every
weapon config with `data` gets `parameters/decal_available` and an empty `data/decals`, as
armour's).

`weapon_decals_026g.asm` at `.srpw`+1200h (3360 bytes, after patch 45's code; +1000h, the section's
second page, until patch 45's round 6), its state (12 bytes, the left button's press) at `.srpd`+FC0h
(+FA0h until then); it begins with eight `jmp near`, its entries:

- **lookup** (+0) and **fill** (+5), called by patch 44 (`weapon_camo_026g.asm`, -DDECALS): what a
  weapon's bake paints. lookup: the camouflage (`data/camouflage`, as patch 44 read it) and the
  decals (`data/decals`, where a decal upgrade appends {texture, low, high}, the record's u64
  put in by the game's config merge); patch 44 bakes when there is either. fill: the
  camouflage's layer of the parameters (its diffuse and `_smap`), and for each of the first two decals the layer P +
  i*270h: the texture, `_nmap`, `_fmap`, `_smap` and the float4x4 the editor unpacks from the u64
  (0x263D00), its point 1.0 lower (a weapon's y -1..1 in the u64's 0..2) and its two sides halved
  (a weapon's decals are half a character's); `_<texture>_<high><low>` after the baked files'
  name. A decal never placed (u64 0) goes on the left of the receiver, the second on the right.
- **pick** (+0Ah): the decal preview's `call 0x264960` at 0x265999 (5 bytes): for the weapon above
  the workbench (patch 45's table on, patch 32's weapon shown, the edit's host the window's item)
  the mouse's ray in the weapon model's space (the inverse of bone 1's skinning of the frame, read
  from the weapon's render instance, times the transform patch 45 publishes at `.srpd`+F50h; none
  before patch 45 has drawn the weapon at the bench) gives the point of
  it nearest the weapon's long axis and its direction reversed as the normal (the decal looks
  along the ray; its projector and occlusion find the surface); a ray behind the eye, more than
  0.25 m off the axis or beyond its ends misses. Else the original's pick on the character.
- **decode** (+0Fh): the preview's `call 0x263D00` at 0x2659B2 (5 bytes): the weapon's decal at
  the weapon's transform, so the preview's box is drawn on the weapon at the bench.
- **bake** (+14h): the editor's bake, 0x2641A0 (`push ebp / mov ebp,esp / and esp,-8`, 6 bytes)
  is `jmp bake` and a nop. For the weapon: the click picks, packs the u64 (0x264A10), accepts it
  (0x263950: the record, `46 05`) and tells the movie (`root.exit_decal_edit`); the start's and
  the cancel's bakes do nothing (the weapon keeps its textures). The server sends the account
  after a weapon's `46 05`, the lobby builds the weapon again and patch 44 bakes the new place.
- **start** (+19h): the start's `call 0x264CF0` at 0x263938 (5 bytes), for armour and a weapon:
  the edit goes on only when the record at +D52Dh is the edited decal's (its id +D524h) in a
  decal's slot (a weapon's 0 or 1; armour's not 3). The game's start writes the decal's index and
  record only when it finds the record, so a "change" clicked on a decal just dropped into a slot,
  before the server's answer put its record on the item, kept the last edit's index and the
  preview read `data/decals` past its end (the owner's crash of 2026-11-26 at 0x26517A, on
  trousers with only a camouflage). Otherwise the edit is off (+D514h 0), the movie leaves it
  (`root.exit_decal_edit`: the window's controls unlock) and nothing is queried; a "change" once
  the answer is in edits. On a weapon the decal's index in `data/decals` counts the records of
  slots 0 and 1 (a weapon's camouflage is in slot 2).
- **click** (+1Eh): the character's mouse key handler, 0x265C20 (6 bytes, `jmp click` and a nop),
  which places the edit's decal on the left button's release: in a weapon's edit only when the
  cursor is within 5 pixels of where the button went down. A drag (patch 45's left button turns
  the weapon) places nothing; a release with no press seen (the movie's "change") neither.
- **textures** (+23h): the host's config callback's `call 0x264F80` at 0x264F4D (5 bytes; 0x264EA0,
  armour's and a weapon's): 0x264F80 reads the texture of `data/decals[+D52Ch]` with no bound. It
  is called only when the merged config has that entry, a table whose first value is a text;
  otherwise the edit ends as start ends it, and the return skips the callback's bake of the host
  (to 0x264F68, `WEAPON_DECALS_AFTER_HOST_BAKE`), so the character keeps the look it has.

Everything else, armour's decals but for start's and textures' checks, the squad panels and a
match: the original's code. No base
relocation is under a site and no branch aims inside one; the code holds absolute addresses (the
exe is never rebased). The movie: a weapon's upgrade window shows one decal slot when it has
`decal_available` (`UpgradeWindow.as`, `WEAPON_DECALS`). Rendering and the lobby only: no row in
`../crates/session/src/v026g/simulation_changes.tsv`; a game without the patch shows the weapon
without its decals. `../docs/notes/client_patch.md` section 3.44.

Checked: `selftest_026g.py` check 47 (the sites in the original and the build, their callers,
nothing aiming inside, no relocation, the code's calls and branches, `.srpw`'s two pages) and
check 44; `check_weapon_decals_026g.py` (Unicorn, the cases in its header, with patch 45's own
transform: 233 checks, the owner's crash among them; the crash's full dump replayed with this build's
code, 2026-11-26: the start ends the edit, the callback goes back past the bake, where revision 74
faults at 0x26517A with EAX 102h, and the jacket's edit still queries) and
`check_weapon_camo_026g.py` (the camouflage alone as before). **Not run in a game**: the preview on
a weapon, the place the click gives and the bake of a decal on a weapon are read and emulated
only.

### 48. An upgrade dropped on a weapon in its window is shown at once (the next release's revision)

The owner's request (2026-10-21): "can equipments in general be more responsive? I want the scope
to be equipped and see the results a few frames after? Or camo?", and "the server can be in the
background". Where the time went (`../docs/notes/client_patch.md` section 3.45): the lobby client
sends its messages only at its own tick, every ~505 ms (the packet logs: a request leaves 0 to
505 ms after the drop, 250 ms on average); the server answers in 2-3 ms (locally; a network's
round trip live); then the character's player is made again; a camouflage's first bake is ~40 ms
of GPU and compression (the game's own log lines). Now the drop itself changes what the character
is built from; what is sent is not changed and the server's account stays the truth.

`upgrade_preview_026g.asm` at `.srpw`+2000h (1638 bytes, the section's third page), its state
(A0h bytes: the window's item, the queue of changes, the revision last given and its upgrades,
the last query's time and kit) at `.srpd`+D60h, after the patches' mount's and before patch 32's; seven `jmp near`, its entries:

- **relocate** (+0): relocate_upgrade_item's handler (0x29A8B0), `mov edx,[esi+4620h]` at
  0x29A9B2 (6 bytes, `call` and a nop), before it writes `46 01`; and **drop** (+5):
  drop_upgrade_item's (0x29A9D0), `mov ecx,[esi+4620h]` at 0x29AACF, before patch 30's `46 02`.
  For the window's weapon (patch 32's mode 1, its item the host, the lobby character's window
  open): the change is queued ({upgrade, the record's dict id, slot}, or "take off"), a log line
  is written ("srp: upgrade preview: item <host>, upgrade <id>, slot <n>") and setup_profile is
  called at once. A scope's record holds the variant made for the weapon, as the server's
  (`ScopeFits`): the first category-22 entry of the items dictionary whose config's
  `srp_scope_fit` names the scope and the weapon (by name or dict id); none: nothing is queued.
- **account** (+0Ah): the 0x87 reader's last call (`call 0x270320` at 0x270313): each account
  answers the oldest queued change (srp pushes the account after every `46 01` / `46 02`, a
  refusal too).
- **find** (+0Fh): patch 32's two finds (`weapon_preview_026g.asm`, -DFIND) call it; it calls the
  stash's find_kit_or_show, then, for the item a change was queued on and shown from the account's
  profile, builds the character from the stash's scratch: the account's profile, the queue
  applied to the weapon's record in order as the server applies it (a put leaves an identical
  record as it is, else takes the upgrade and what is in its slot off and adds it when there is
  room; a take-off takes it off), and a kit revision of its own (`0x80000000 | n`) that stays the
  same while the weapon's upgrades are the same, so the account confirming the change makes
  nothing again (setup_profile's early return).
- **again** (+14h): setup_profile past its early return, `cmp dword [ebx+0D2C4h],-1` at 0x284B89
  (7 bytes): for the lobby's own character, a player being made of the same kit's id and revision
  is what is asked: it returns (a call waiting for that player is dropped: this one is newer);
  with no player being made the query's start time and kit are kept.
- **made** (+19h): on_player_ready, `cmp byte [ebx+0D2C9h],0` at 0x284F7F (7 bytes): for the lobby's
  own character a log line "srp: lobby character's player made in <n> ms" (the lobby's clock,
  [menu+9Ch]+584Ch, since the query), then the original's comparison.
- **early** (+1Eh, 2026-10-23): setup_profile's early return, `cmp byte [ebx+0D2C8h],0` at
  0x284B7C (7 bytes, its last test before `jz 284CF8h`): for the lobby's own character it returns
  early only while no player is being made (+D2C4h -1); otherwise the call waits for that player
  (+D2C8h) and on_player_ready makes it next, as the original does for another kit. A call for
  what is being made still returns at `again`. Patch 45's round 4: an upgrade window closed while
  patch 32's scratch's player was being made showed the window's weapon afterwards.

The log lines go through the game's own function (`{0x9DAF4C | 1, 0, [0x1F1D614]}`, as every
game line's caller builds it; round 2: the first build passed an empty one and nothing was
written).

A refusal: the account comes back without the change, the weapon's upgrades differ from those
shown, the character is made again from the account's. Armour windows, the squad panels and a
match: the original's code. No base relocation is under a site and no branch aims inside one;
the code holds absolute addresses (the exe is never rebased). The lobby only: no row in
`../crates/session/src/v026g/simulation_changes.tsv`.

Checked: `selftest_026g.py` check 48 (the sites in the original and the build, the handlers'
registers, the 0x87 reader's last call, setup_profile's ways to 0x284B89, the code's calls and
branches, `.srpw`'s three pages); `check_upgrade_preview_026g.py` (Unicorn, the cases in its
header: the game's own setup_profile, profile copy and config lookups; the quick close through the
movie's two handlers and the game's own on_player_ready, with and without `early`). **Not run in
a game.**

### 49. The game stops at its start without a patch its release requires (the next release's revision)

The crashes of 2026-10-21 (`../docs/notes/required-patches.md`): players whose updater could not
download patch_26 and patch_27 started the revision 27 exe without the launcher; patch 27 skips a
missing number, so the game ran on older content than the server's and crashed in matches (an
unknown item id in a profile, other animation ids in a world snapshot). Now each release's exe
knows the patches of its release and does not start without them.

In `mount_patches_026g.asm` (patch 27), the probe's missing case (`CreateFileA` fails with 2, file
not found, or 3, path not found) tests n in a bitmap of 32 bytes (`needed`, bit n of byte n/8,
`bt [edx+needed],ecx`): a clear bit is a number skipped, as before; a set bit goes on to the same
fatal call as a file that cannot be opened, before anything is mounted: "Cannot open
resources.db.patch_<n> (error 2). Please run the Skhid launcher again." (error 3 for a missing
folder on the way), the lowest such n. The code grows from 707 to 759 bytes at `.srp`+400h (before
patch 30's +700h); nothing else changes and no new site.

The bitmap sits right after the "Cannot open" text, before the state's address at the .bin's end.
The checked-in .bin holds zeros: a build without the option requires no patch (local and test
builds). `patch_026g.py --required-patches=12,14,17,...` (and `make_client_026g.py`, passing it on)
writes it into the build's copy; only those bytes and the PE checksum differ. `release/build-zip`
passes the numbers of every row of the offered-patch list (`release/patches.tsv`; `--test`:
`patches-test.tsv`), which `release/release.sh` gives it with `--patches` after `upload-patch`
added the release's new patch: one command, and each release's exe requires exactly what its
server offers. `build-zip` reads both exes back (`lib.sh`'s `exe_required_patches`, which finds the
text and reads the 32 bytes after it); `release.sh` and `release/deploy` refuse a ZIP whose exe
requires other patches than the server data offers, or none (an exe from before patch 49).

With the launcher nothing changes: its updater fetches the listed patches before PLAY is on. A
game started some other way without a patch now stops at once with the message, before any
match. A patch is never removed from a player's folder by this; one the list no longer offers is
simply not required by the next release's exe (and still mounted when it is there). The lobby
only (start-up): no row in `../crates/session/src/v026g/simulation_changes.tsv`.

Checked: `selftest_026g.py` check 49 (the default build's bitmap zeros; the `bt` and its way to the
fatal; against the build without the option only the bitmap and the checksum differ; the list
read back by `patch_026g.py` and by `release/lib.sh`; bad lists refused) and check 27 (the texts,
the ways out); `check_mount_patches_026g.py` (Unicorn, as is and rebased: a build requiring 1,
12, 14, 17 and 255 on folders with all of them, with more, with a required one missing, path not
found or a folder by its name; revision 27's list without 26 and 27, the case of 2026-10-21,
stops at patch 26); `release/test.sh` (the stand-in build-zip given the list, the new patch
required after `--resources`, a ZIP that requires fewer refused before the swap, `deploy`'s
refusals). **Not run in a game.**

### 52. A key in the lobby no longer kills the game when the focus is on a dead object (the next release's revision)

The owner's local game died on 2026-10-22 at 04:44 in the lobby, about a second after an upgrade
(the second of two upgrades five seconds apart): `ACCESS_VIOLATION` reading 0x14 at
0x77200B. The crash report's own frames (0xFFFFFBD8, 0x786310, 0) are not the stack; the dump's
stack is: lobby_menu's key handler (0x26CB80) invokes `root.has_active_window` (0x26CBF9, through
0x511600 and the AS3 VM), `LobbyMenu.has_active_window` reads `stage.focus is DropdownMenu`, and
the Stage focus getter's thunk (0x7750F0, member pointer 0xAFF180, ThunkInfo "focus" at
0x8F1E40) calls the getter 0x771FA0 (return address 0x775125 on the stack).

The getter is Scaleform's `Instances::fl_display::Stage::focusGet`: it locks MovieImpl's focused
InteractiveObject (the weak pointer of `FocusGroups[FocusGroupIndexes[0]]`), takes its
AvmInteractiveObj and that one's ActionScript object (`GetAS3Obj`: the raw pointer, else the
collectible one) and reads the object's traits type for an InteractiveObject, without testing
the object. Scaleform's own `FocusManager.getFocus` tests it (`if (ido && ...)`), and so do the
key dispatch (`MovieRoot::OnKeyDown`) and the focus events (`HasAS3Obj`). The display object
outlives its ActionScript object when the collector frees that object (`~DisplayObject` calls
`AvmDisplayObj::ReleaseAS3Obj`), and AS3's `removeChild` leaves the focus where it is (only an
unload resets it, `MovieImpl::ResetFocusForChar`): a focused object that was taken off the
stage, and then collected while something still held its display object, is such a one. The dump
holds the stacks only, so which object it was is not in it; neither patch 52 nor the lobby needs
to know. At the crash esi (the focused object) was 0x0D4386A0, eax and ecx 0.

**The patch.** In every full build (with and without the late join, and
`--cave=hash-mismatch`), the 46 bytes from 0x771FED (`test eax,eax` after the interface call) to
0x77201B (the result's assignment) become the same reads with both tests: no AvmInteractiveObj,
or no ActionScript object (both pointers 0, the collectible one with only its bit 0), goes to
0x772031, the null result a focused object of another type already got. `stage.focus` is then
null, as it is in Flash for an object no longer on the stage, and the key goes on as with no
focus (the key dispatch already skipped such an object). ecx is the only register used, as
before; at 0x77201B eax is the object, as before. Every jump of the old bytes stayed inside them,
nothing else aims inside, no base relocation is under them. The lobby and the hud only: no row
in `../crates/session/src/v026g/simulation_changes.tsv`.

Checked: `selftest_026g.py` check 52 (the getter before and after, its member pointer and
ThunkInfo, the key handler's invoke, no relocation and no branch inside; cert-only keeps it);
`check_stage_focus_026g.py` (Unicorn: focused InteractiveObjects by either pointer given by
both; another type and no focus null in both; no ActionScript object, and an interface that
gives none, fault in the original at 0x77200B and 0x771FF8 and give null in the build; every
full build the same). **Not run in a game.**

The 2026-10-27 PIN-entry crash exposes the same missing receiver in a second path:
`AvmTextField::OnCharEvent` (0x79D360) calls `EventDispatcher::WillTrigger` (0x74A860)
with no AS3 object, reaching the null read at 0x74A800. The Rust `text_input` module
extends patch 52 with a lohook at 0x79D369. Its borrowed `DetachedTextInput` handle
recognizes the raw/collectible receiver exactly as the native code does; only a
missing receiver can set BL to false and leave through the native epilogue at
0x79D4AD. The editor then ignores this stale character. Attached fields retain the
original dispatch and insertion behavior, including tagged collectible pointers.

`RoomsWindow` owns focus transfer across its redraw: clear focus before removing
an input, then restore the text selection only when the replacement view has an
input. Joining a room and hiding the window release focus. `RoomsCreate` no longer
tries to restore focus independently after its redraw callback.

Checked: `check_text_input_026g.py` reproduces the original null read and verifies
normal and detached events, Cyrillic/digit/control characters, both receiver fields,
tagged pointers, registers and stack. The Rooms Ruffle harness verifies focus is
released before removal, restored with its selection after redraw, and released on
hide. Native in-game retesting is still required.

### 53. Research, mode 5 (the next release's revision)

Research as 0.27d shipped it (`../docs/notes/research_mode.md`: the rules, the data, the inventory
of the builds; the owner, 2026-10-22: "will go into the next one", not revision 28). 0.26g has none
of 0.27d's capture code and its rule and world-object layouts drifted (the rule base grew 78h, the
world objects were reworked), so the rule is implemented in Rust on 0.26g's interfaces, with 0.27d's
disassembly as the spec, and the units are not world objects: the rule tests the players'
positions against the units' shapes, which the mode config carries (`capture_zones`).

- **The rule** (`research_arena`, `Rule`): game_match_rule_base (0x313900, type 5) and
  0.26g's twenty slots: 7 events (`(type, data, time)`, as the world's dispatcher 0x2D1EA0 passes
  them; a kill, `{killer, victim}`: "kill invader"; the first build took `(type, time, data)`, fixed
  after #297's review), 8 and 9 a roster
  place entered or left, 11 the world (its tick a delegate at the end of the world's second tick
  list, numbered by the world's counter, as timelimit_rule_core's 0x318050), 12 the blackboard, 15
  and 16 the state (21 + 96 bytes a unit, little-endian, `rr_write`'s layout; 15 writes it field
  by field through the game's writers, as tdm does, so the hash mismatch dump names each field;
  16 takes the reader and a dword it does not read and pops both, `ret 8`, as the game's rules
  do: the first build's `ret 4` crashed both clients at their first synchronization,
  `../docs/notes/client_patch.md` §3.50), 17 the hud's team points, 18 completed (the end time);
  the rest the game's (0x266710 the delete, 0xF1900.. the resource's, 0x8FE10 the priority,
  0x316540 the link resolver). Its vtables carry game_match_rule_base's RTTI locators.
- **The cook**: a client rule cook as tdm_rule_core's (0x2F41E0, 0x2063F0: class at +8, the thread
  at +14h, 8 at +18h, the game at +20h), class 0x1E0 (`RESEARCH_CLASS`; register_cook's table has
  0x206 places and nothing registers 0x1E0; a taken class is left alone and Research is not
  registered), its create reading `mode.parameters` through the game's own look-ups (0xF6B10,
  0xF6C00). The mode configs list it: `rules [93, 91, 480, 94]`. Its vtable carries an RTTI
  locator of its own, `research_rule_cook`: a translate_query_cook, shaped as tdm_rule_core_cook's
  hierarchy (its base class descriptors reused), not tdm_rule_cook's (the first build's).
- **The tick** (`research-rule`): only in play (the time rule's state 3, world+18FE4h);
  the players of the places entered, alive (+33Ch) and in the world (+33Fh), their team (+6B8h ->
  +45ECh), feet (+43Ch, the player's transform) and capsule (half its height from the character
  controller, `[[+494h]]` +1D0h/+1F0h, as get_transform 0x7F5C0 takes it; 0.38 m round): inside a
  unit when the capsule standing on the feet overlaps one of its shapes (the first build took the
  feet for the capsule's centre: a floor up to 0.9 m over a unit took it); the units' capture (0.27d's 0x324070), the
  teams' points (0x31EEC0), the end 3 s after 100; the shares of a capture (0.27d's water-fill,
  0x31E920) counted in the statistics' events 6 and 18 (hundredths), a kill invader in event 10;
  the statistics' tail: `m_team_points` the scores, `m_winner_team` the leader.
- **The hud**: `cmp dword [edi+20h],4 / jne 0x23B3FC` at 0x23B3DE of game_world_ui::update_ui
  becomes a `call` of the hud stub: in mode 5 `research_update_hud` sends `root.research_update` (numbers
  only) at each change and every 60 frames, and the units' messages through the hud's
  parameterised message (0x2375C0); then the compare and its branch. `cmp eax,4 / jne 0x23B36A` at
  0x23B351 (the match's first message by mode) becomes a `jmp` of the welcome stub: mode 5's is
  `st_start_match_welcome_message_5`.
- **The section** `.srpx` (0xA42D000, after `.srpw`'s three pages) is the arena of the later
  patches ("The arena" above, client_patch.md 0.3; its data and state in `.srpxd` since 2026-12).
  Research has its first blocks: `research.code` (the 256 bytes of `research_026g.asm`,
  four `jmp near`: research_register, research_hud, research_welcome and research_icons;
  then the Rust code and its constants), `research.data` (the cook's RTTI type descriptor, whose
  name cache type_info::name writes) and `research.state` (`rn_state`: the cook, the hud's
  cache; zeroed), linked from source (`python link_026g.py` prints their addresses). The next blocks are patch
  54's, the engine library's and patch 58's.
- **The register hook**: `mov eax,ebx / call 0x1EC170` at 0x1E9B4C of the game's constructor (after
  its own client rule cooks) becomes a `call` of the register stub, which registers the cook once
  and does the two instructions.

The Research-only Rust port comes from `feat/rust-port` commit `195bad01`; other patches
keep their current-main implementations. The port retains the rule layout, wire format and
integer simulation. `arena_rt` supplies the no_std memory intrinsics; NASM aligns every
Rust entry to 16 bytes and preserves the game's calling convention.

The additional icons hook wraps `update_player_icons` at 0x23B207 and sends projected
world markers from Rust. The top HUD has no capture caption; its occupied point grows by 34/24.
World markers grow from 24 to 34 px. Both displays use the retail crossed-swords artwork with a two-second
elapsed-time pulse. World markers have alpha 0.55 and fill alpha 0.12, under player icons.
Their parent fades out in 200 ms and back in 300 ms while the viewed player aims (iron
sights or scope); the separate top HUD stays visible. See `research_mode.md` for the
camera checks and payload. This presentation change does not change the simulation.

A simulation change for mode 5 only: modes 2 to 4 compute what they did; no exe without the patch
loads a mode-5 config (the class has no cook there), so a server offers Research only to games
with it. No base relocation is under a site and no branch aims inside one.

Checks: `cargo test -p research-rule` (the rules: captures by 1 and 2 players, contested, the fall
back, draining and taking, the owner refilling, the water-fill, the points and the end, kill
invader, a place that left, the wire and its refusals); `check_research_026g.py` (Unicorn: the
constructor's hook registers the cook once and goes on as the original, a taken class; the cook
makes the rule from a mode config with the game's look-ups; set_game_world_core links the tick;
a capture at 20 s and its event, nothing outside play, the points in the statistics' tail, kill
invader, serialize (rr_write's bytes through the game's writers; with the hash mismatch dump on,
the 88 fields by name) and deserialize (two arguments, 8 bytes popped), the game's own serialize
and deserialize loops over a world's rules with esp as before, the hud's points (the alive counts
left), completed; update_ui in mode 5 and 4, the messages; the first message by mode);
`selftest_026g.py` check 53 (also: every slot of ours pops what tdm_rule_core's and
tdm_rule_cook's in its place pop; the cook's RTTI hierarchy). The first local test (2026-10-22)
crashed at the first synchronization (slot 16, fixed) on a scrambled level (pack 1's vectors,
fixed in pack 2). **Not yet run in a game since.**
### 54. The artefacts: Spring's aim time and no slow from bullets, Lifebone's heal, one press for every artefact of a kind (the next release's revision)

The owner's decision (2026-10-22): the three combat artefacts buffed, best one of each, a stack
of one kind still adding up. The rules: `../docs/notes/artefacts.md`. The numbers are in the
configs (`../scripts/content-edit/artefacts.tsv`: Spring's passive speed, the two new
`aim_time_mod` keys and `active/stopping_power_mod`, Lifebone's regeneration delay); the patch
does what no config of 0.26g could.

- **Spring's aim time.** Its loader 0x33ACF0 reads a fixed set of keys into five character
  modifier nodes (passive: movement speed, max_carried_weight, 0 in retail; active: movement
  speed, stamina regeneration and spending) and the duration; none is aim time. At 0x33AE13 (its
  active's third node) `artefacts_026g.asm` makes the passive's second node aim_time (49) with
  `passive/aim_time_mod`, and fills a sixth node at +3B8h, aim_time with `active/aim_time_mod`
  (and a seventh at +3C8h, below). The two are after a Spring's own fields: its two sizes
  (artefact<artefact_spring_core> 0x3B8 at 0x25E7A8, the bare core 0x398 at 0x2EEA74) become
  0x3D8. The active's link (0x311BC0) and unlink (0x311DA0) take them in and out with the
  three others, so they are linked
  exactly while they are (a deserialized active Spring links it through 0x311BC0 too). The
  getter (0x2D5AE0) sums a list's nodes: a stack of Springs adds up.
- **No slow from bullets while a Spring is active.** A hit's stopping power slows its target:
  the player's stagger (0x2DBCD0, every tick) sums the stopping power of the hits of the last
  0.5 s and makes -min(sum, 0.5) the player's own movement_speed node (+2F4h); nothing scaled
  it. At 0x2DBD89 the sum becomes M42(sum), the getter on list 42 (artefact_synergy, read by no
  code of 0.26g and set by no config): times max(0, 1 + its nodes). A Spring's active has a
  seventh node there, +3C8h with `active/stopping_power_mod` (-1), linked and unlinked as the
  aim node; the object is 0x3D8 bytes. A hit's stamina damage is not changed.
- **Lifebone's heal.** Its enable_active (0x312250) removed the hand and leg injuries only. After
  them (0x3122AA, where the time is still its argument) every body part's pool (the table
  `heals`: `pain`, `body`, `head`, `left_hand`, `right_hand`, `left_leg`, `right_leg`) is
  found by name (0x2E58B0) and filled with increase_health (0x32A420, Hmax - H), as a medkit
  heals a pool (0x33D9C3). The four limbs since the owner's 2026-11-14 report ("larkspur doesn't
  heal body parts when active"): before, a limb lost its injury and kept its health, which the
  hud's doll and a leg's slow read (`../docs/notes/artefacts.md`). `infection` is not filled.
- **One press, every artefact of a kind.** artefact_base::action (0x313300) activated the
  artefact pressed only, when it was in its passive with no cooldown. At its entry a key-down
  now activates the pressed one and every other artefact of the same class (vtable) and kind 1
  in the inventory's artefact slots (13..18) that is ready, each as action does (enable_active,
  its effect 0x313350, the time, state 4), and returns: a press of one cooling or active still
  fires the ready ones. A key-up goes on in action. Different kinds keep their keys. Ready
  includes patch 109's cap (2026-11-07, its entry `artefact.fire`): a copy past the first 4 of
  its kind in the containers is not fired and stays ready, so a press fires at most 4.
- **Onyx: a stack is a longer burst, not a stronger one** (the owner, 2026-10-25; its numbers,
  -75 % for 3 s, in `artefacts.tsv`). Its enable_active (0x3128C0) sets the active's time left
  (+F14h, ms) from `active/duration`; the press above, when the kind's enable_active is Onyx's,
  first counts the ready ones it fires (n) and adds (n - 1) x 1000 ms to each fired one's +F14h,
  so they are active 3 s + (n - 1) s and end and cool down together. Each Onyx protects its
  parts with its own hit callback (0x312BF0, one per protected part in the pool's list): in its
  passive (state 3) damage and piercing x `passive/*_mul`, else damage - min(absorb_total,
  damage - damage x `active/damage_mul`) and piercing x `active/armor_piercing_mul`; n active
  Onyx multiplied a hit n times. At 0x312C03, its state test, an active Onyx that is not the
  first active Onyx (its class) of the slots 13..18 returns (`ret 0Ch`) and leaves the hit as it
  is: n active Onyx reduce it once. The passive and an Onyx in no slot go on as before.
- **Onyx's pop-up.** Onyx's client update (0x25F640, slot 0 of its wrapper's vtable 0xA06118,
  ebx = the Onyx +F20h) shows the activation hint (+2F0h, a localization key, fixed text) with
  set_parameterized_message 0x2375C0 (size 21h, shift 14h, 3000 ms) when it sees the state turn
  4 for the local player's Onyx: once for each Onyx, all the same text. At 0x25F9DD (`mov ecx,
  [ebx-0C30h] / push 0BB8h`) the time on screen becomes the active's time left (+F14h), and of
  the Onyx fired by one press (state 4, the same activation time +2A0h) only the first of the
  slots shows it. The hud movie's set_parameterized_message writes a text's `%s` as that time in
  seconds (rounded up); all language hints say "75% for %s s" (`localization/*.tsv`). Not `{s}`:
  the game's localizer (0x1FEF90) makes `{NAME}` the key bound to action NAME (`{USE}`) and any
  other name nothing (the owner's test of `{s}`: "for  s.").

The code is `artefacts_026g.asm` in the arena (`.srpx`, "The arena" above): its block
`artefacts.code`, a code page after Research's two (0xA431000 today, as linked): eight `jmp near`
entries, global symbols the hooks jump to (artefacts_loader ... artefacts_popup), 1088 bytes in
all. No base relocation is under a site and nothing aims inside one. Only in the builds with the
late join.

**Call shapes.** The eight sites are declared in `INSTALLS`: Spring's active link 0x311BC0, its
unlink 0x311DA0 and artefact_base::action 0x313300 are ENTRY (their first bytes jump to ours;
ours goes on in the function or, for a key-down, returns `ret 8` itself: each pops what the
function does, 0, 4 and 8, checked by the self-test against the original and `abi.tsv`); the
loader's 0x33AE13, Lifebone's 0x3122AA and the stagger's 0x2DBD89 are JUMP (from the middle of
the game's code, back at the same stack depth). The patch hands the game no pointer: no
callback, no vtable. Each hook's arguments were read against the game's callers: the loader's
registers (0x33AE0B), the link's eax (0x311946, 0x311A4F), the unlink's pushed Spring
(0x311973), Lifebone's time at [esp+14h] with its four pushes, action's (pressed, time) as
inventory::action 0x2FCAA0 pushes them for its vtable +2Ch call, the effect 0x313350's (the
artefact, the time), increase_health's (time, amount) as the medkit at 0x33D9C3, the getter's
(B, k) as 0x3118D0 passes them, and the stagger's sum at [esp+14h] (its argument slot) on both
ways to 0x2DBD89.

**Revisions.** It changes what a match computes (every game runs every press and every
modifier), so a server asks for the release's revision, and
`../crates/session/src/v026g/simulation_changes.tsv` has its `next` row. The exe reads the two
`aim_time_mod` keys: it goes with the edit list's resources.db patch (patch 49 makes the release's
exe require it). `../docs/notes/client_patch.md` section 3.51 has the proof.

Checked: `selftest_026g.py` check 54 (the six sites and the two sizes before and after, no
relocation or branch inside, the code, its exits and calls, its texts), the arena's layout
(`artefacts.code` at 0xA431000) and the call shapes (the three ENTRY sites' `ret`);
`check_artefacts_026g.py` (Unicorn, the game's own code: the loader with the config lookup on
a binary config of the release's numbers, both Springs' links with the getter: aim time x0.95
passive, x0.85 active, x0.7 for two active Springs, speed x1.05 / x1.15 / x1.3; Lifebone's
enable_active with made-up pools: every body part's full (a limb's at the maximum Strong Bones
gives it too), `infection`, a full pool and a missing one left alone; an
inventory of two Springs, an Onyx, a Spring cooling and one active: one press fires the ready
Springs alone, the Onyx alone, a key-up nothing, a cooling Spring's key the ready one, and each
such press starts the cooling Spring's (and a cooling Onyx's) cooldown again, a press that fires nothing none; the stagger with made-up hits: -0.45, -0.5 at
most, an old hit out, and 0 with an active Spring in the build; through the game's own callers, a
slot's key through inventory::action 0x2FCAA0 fires both Springs, whose own enable_active
0x3118D0 links their nodes (aim x0.7, speed x1.3) and whose disable_active 0x311970 unlinks one's;
Onyx with the game's enable_active, countdown 0x3127E0, end test 0x312A50 and hit callback:
1, 2 and 3 Onyx pressed once are active 3, 4 and 5 s (the original: the pressed one, 3 s), a hit
of damage 1 and piercing 0.5 is 0.4 and 0.2 through all their callbacks (the original 0.4^n),
after 3 s one has ended and two or three have 1 or 2 s left; a cooling Onyx beside a ready one:
the ready one alone, 3 s, x0.95 x0.25; two Onyx active from two presses: x0.25 once; the end of
Onyx's client update from 0x25F9DD with set_parameterized_message stubbed: the hint once, 3000,
4000 and 5000 ms on screen (the original: once for each Onyx, 3000 ms), and once for each of two
presses; 80 / 79 checks). The edited retail Spring config was read by
the build's loader too (aim -0.05 / -0.1, stopping power -1). Against the build of `main`
5e03028, the default build differs in the eight sites (0x25E7A9, 0x2EEA75, 0x2DBD89,
0x311BC0, 0x311DA0, 0x3122AA, 0x313300, 0x33AE13), `.srpx` one page longer (the artefacts'
page at 0xA431000, its first four pages as they were) and the headers that follow (compared
section by section). **Not run in a game.**

### 58. The keys 1, 2 and 3 pick a kit; a match chat option (the next release's revision)

A player's asks (2026-10-21, board T29): "before respawn, add key shortcuts for change loadouts
1 2 3. i sometimes missclick", "option to turn off in-game chat". The rules:
`../docs/notes/match-hud-options.md`.

**The keys.** A key in a match reaches the game world's `on_keyboard_action` (0x25CD00,
slot 0 of its input vtable 0x9FC588; the input world, the DirectInput key, the kind 1 down, 2
up, 3 held) before the player's handler. The hud movie gets no key there (only the chat's
handler hands keys to it, while the chat is typed in), so the movie cannot see 1, 2 and 3 by
itself. The kits are shown by the hud (`root.show_profiles_selector`, 0x2383B0) together with
the cursor (`show_cursor` 0x23A930, the hud's +2DCh, the handler's +2E0h): on the death screen
and before the start (patch 31). After its Tab test the function asks the kind at 0x25CD41
(`cmp dword [ebp+10h],1 / jnz near 0x25CF0D`, edi = the handler); the patch jumps there to
`match_keys_keyboard`, which for a key 1, 2 or 3 (DIK 2..4) going down while the cursor is
shown, and was at the input tick before (below), invokes the hud movie's `root.select_kit_key(0, 1 or 2)` (an unsigned int, as the hud's
other calls on `[[[hud+8]+108h]+4]`), then goes on at 0x25CD4B (or 0x25CF0D for any other
kind) as the original: the key is not taken, the player's handler gets it as before (a dead
player sends no input, 0x1F7883). The movie (`HUD.select_kit_key`) does what a click on that
kit's tab does (`ProfileSelector.pickByKey`: `tabPage.selectedIndex`, whose change calls
`profile_changed` as a click's does), and nothing when the kits are not shown, the chat is
being typed in (between `focus_chat(true)` and `focus_chat(false)`, or the focus on its input), the kit cannot be played (`enabled`, as its greyed tab) or is the one chosen.

**A key pressed before the kits came picks nothing** (2026-10-25; the owner: "I often press 3
mid-fight to heal with the medkit, I die, and I swap to my 3rd kit"). Every `game::tick` runs
the input world's tick (0x3B7BD0) before the game world's update, which shows the kits when the
player dies. The input tick polls the keyboard (DirectInput's buffered events since the poll
before), calls every input handler's slot +14h, then hands the keys out: each event a kind 1
(down) or 2 (up), then a kind 3 for every key held. So the first tick on the death screen
handed out, with the cursor shown, a 3 pressed in play in the frame of the death, and the kit
was picked and sent (0xDE) at once. The patch points the game world's handler's slot +14h
(0x9FC59C, `ret 4` at 0x75AF0) at `match_keys_poll`, which after each poll sets the kits'
screen's state `kit_keys` from the cursor: CLOSED (not shown), OPENING (shown, not at the poll
before: a key of this poll may have gone down before the kits came), OPEN (shown at both).
`match_keys_keyboard` picks only in OPEN. A key held from play into the kits makes no kind 1, and
one pressed in their frame is OPENING's: either picks nothing until it is let go and pressed
again on the kits. And, the owner's rule after that: a player still pressing 3 to heal just
after the death presses on the kits before seeing them, so the keys pick nothing for
`KIT_KEYS_DELAY`, 1 s (300 ms until 2026-11-18), after the kits appear. OPENING carries the time of the poll that
first saw the kits (`kit_keys_since`, GetTickCount through its import 0x870090), and a poll
moves it to OPEN only 300 ms or more after it (unsigned, over the wrap); CLOSED clears it. A
key pressed in those 300 ms and held into OPEN picks nothing until let go and pressed again.

**The chat option.** The gameplay options' option 4 (`options_item_bool` named
"g_private_messages_in_game", 0xA064FC; the checkbox `_no_in_batle` of `main_menu.swf`,
labelled "Disable private messages at the time of battle") names no console variable: the
options' constructor finds no command of that name (0x260E90), the timeline greys the checkbox,
and nothing reads it. The game world's constructor calls the hud's at 0x1F6845 (`game::game`
makes the game world before it queries the configs, so before `startup.cfg` and `user.cfg` are
run and before the options look their variables up); the patch calls `match_keys_hud` there,
which calls the hud's constructor and then registers, once, a `cc_bool` of that name on a byte
of its own, saved in `user.cfg` (`cc_value<bool>` 0x1DDB0 through the engine library, then the
cc_bool vtable 0x9E7C4C, as the hud registers its own `show_quests_progress` at 0x2339C9). So
the option is live and kept. The main menu enables its checkbox (where its timeline makes it,
`settingsTabs_15`, and in `Settings.create_content`);
`localization/*.tsv` labels it "Hide chat in match" in all language tables (Chat im Kampf
ausblenden, Ukryj czat na czas rozgrywki, Скрыть чат во время боя, Приховати чат під час бою).
A received line is given to `chat_handler::add_message` (0x208AD0, stdcall: the handler, the
channel, the body, the name, the tag; `ret 14h`) by `process_incoming_text_message` at
0x26B916; the patch calls `match_keys_chat` there, which with the option on, in a match (the
handler's +0Dh, `set_mode`'s flag) and on a channel the hud shows (3 clan, 5 match, 6 and 7 the
teams, 8 squad, 9, 10 srp's room: its last lines at the match's start) returns as add_message
does without it; any other line goes to add_message.
Kept: the server's lines (0, 2), the general and private channels (1, 4: in a match
add_message gives them to the lobby's movie), the player's own lines (the local echo, another
call), and every line in the lobby.

All four in the arena's blocks `match_keys.code` and `match_keys.state`
(`match_keys_026g.asm`), with the late join. No address and no base relocation under the sites
(0x25CD41 ten bytes, 0x1F6845 and 0x26B916 a `call` each); nothing aims inside them. The slot
0x9FC59C is a vtable's pointer in `.rdata`, under its base relocation as before.

Rendering and input only: a kit choice goes as a click's; no row in
`../crates/session/src/v026g/simulation_changes.tsv`. `../docs/notes/client_patch.md` section
3.53.

Checked: `selftest_026g.py` check 58 (the three sites before and after, the code around them,
the option's name used once, the block's code, exits, calls and data, the movies' and the
manifest's parts, the input tick's order and the keyboard's kinds, the slot) and the call shapes
(0x1F6845 and 0x26B916 CALLEE, `ret 4` and `ret 14h` as their models; 0x9FC59C SLOT, `ret 4`;
0x25CD41 JUMP); `check_match_keys_026g.py` (Unicorn): the poll from each state, the kits shown
and not, GetTickCount a stub (CLOSED, OPENING, OPEN at 1000 ms and not at 999, over the wrap
too; `ret 4`, ebx esi edi ebp kept); the keys from 0x25CD41 for
the keys 1 to 5 and Enter, each kind, with and without the cursor and the movie, in each state:
Invoke with `root.select_kit_key` and the kit exactly for 1, 2 and 3 going down in OPEN with the
cursor and the movie, and every case at the original's 0x25CD4B or 0x25CF0D with its registers,
frame and stack; the input ticks, the game's own tick (0x3B7BD0) and keyboard process
(0x3B9AF0) over a made-up input world, for the keys 1 to 4, GetTickCount from 1000 and from
before its wrap: pressed 100 and 250 ms after the kits appear (none), 350 ms after (a pick),
pressed at 100 ms and held into OPEN (none until let go and pressed again), held from play into
the kits, pressed in the frame they came, in play, a respawn then a death: a kit only for a
press handed out 1 s or more after the kits came, the game's handler given the
same keys and kinds as by the original exe (which picks nothing: main's build, run the same way,
picks kit 3 for a 3 pressed or tapped in the frame of the death); the variable: the hud's constructor called with the game world and the hud, its
registers back, one `cc_bool` "g_private_messages_in_game" at the list's head over two calls,
found by the game's lookup (0xEB7C0) and set and cleared by the game's execute (0xEB980) as a
`user.cfg` line; the chat: every channel with the option off and on, in and out of a match,
dropped exactly for 3 and 5 to 10 on, in a match, else given to add_message with the site's
arguments, the stack and ebx, esi, edi, ebp as before. **Not run in a game.**

### 62. One key hides the interface, in a match and in the lobby (the next release's revision)

A player's ask through the owner (2026-10-23): a key that hides the whole interface, in the lobby
too, for screenshots. The rules: `../docs/notes/hide-ui-key.md`.

**The key.** The game's own action `toggle_replay_ui` (19h; the action table's entry 0xA74CA8,
kinds 5, default F11), which in the original shows and hides the replay viewer's controls and
does nothing in a match or the lobby. No new action: the action table (0xA74AF0..0xA74FA0, its
end the key names' start, read by 15 sites) is a fixed table. The game has no screenshot key (no
such action, command or string): players take them with Steam (F12), Windows or other tools; F11
is none of theirs.

**The controls options' row** (the owner, 2026-10-24: "there is no in settings option to switch
it"). The options' list of keys is a table of its own, 28h static rows of 68h bytes at 0xA9DB28
(the action, its label's localization key, the group: 2 game, 0 lobby, 1 chat; the type; two
buffer_strings, the key being set and the key kept, each three pointers into its own 32-byte
buffer), read by six functions of game_options, each counting 28h rows: 0x201150 (a key's
conflicts), 0x201248 (the conflict message), 0x2013BF (a key set: kept in the row of its action),
0x201A19 (the rows sent to the movie, `root.set_keybindings`), 0x201D05 (the keys read from the
binder, `root.set_keybind`) and 0x201F2B (accept: `bind <action> <key>` or `unbind <action>`
through the console for each row whose key changed). The movie only names an action
(`start_bind_key`), so a row for 19h cannot be the movie's alone: a key set for an action without
a row is kept nowhere (0x2013A0) and never applied. The patch links the table again, its 40 rows
and a 41st (19h, `st_hide_interface_action`, group 2, type 1), as `controls` in the arena's block
`hide_ui.data`, and points the six functions at it (their immediates) with counts of 29h. Saving
needs nothing more: the binder's own `bind` command saves every bound action of its 48h bindings
by name (0x207450) and reads them back (`bind_key` 0x207DC0). The label is content edit
`localization/*.tsv` ("Hide interface", Скрыть интерфейс, Сховати інтерфейс, Oberfläche
ausblenden, Ukryj interfejs). The default was the action table's F11 (the options' reset sets
the binder's defaults); since patch 152, whose screenshot key F11 is, the entry is named
`hide_interface` and its default is F9 ("Two keys save a screenshot" below).

**The rows' order** (the owner, 2026-11-23: "in settings many options are not sorted"). The
movie (Settings.as) puts each row in its group's list (game, lobby, chat) in the table's order,
and nothing takes a row by its place: the six functions and the movie name a row by its action
(0x201150 collects the conflicting actions, 0x201248 and 0x2013A0 find a row by its action),
user.cfg by the action's name. So `controls` lists the game's and the added rows together, each
beside its relatives: movement; the weapon; melee, use, drop, hold artefact; the items' three
"next" keys (next grenade, next medkit, next artefact: the owner, 2026-11-23, "should be close
by"); the quick slots; patch 149's other item keys (artefacts, medicines, grenades, the others);
the spot, the chat and both push-to-talks; hide interface and the screenshots; then the lobby's
and the chat's rows.

**Settings > Controls > Bindings** (the owner, 2026-11-23: "so it is visible the whole state"): the
main menu's window of the keyboard and the mouse with every key's action on it (SrpKeysWindow.as)
asks the exe two things at `options.callback` (the Rust `key_bindings`, through hud_options' hook).
`srp_keys` answers `root.srp_keys(table)`: a line per key of the binder's table at 0xA74FA0 (88h-byte
rows {name, code, ...} to a name of 0, the table 0x201D4D reads: `K`, its name "kSPACE", its code,
the dictionary's text) and a line per row of the controls (`A`, the action, the row's key as the menu
has it, +10h: assign_binding 0x2013A0 keeps a key set there, the apply 0x201F40 compares it with
+3Ch); the rows are found as assign_binding finds them, by its table and count (0x2013C0, 0x20140D,
which this patch points at `controls`). `srp_bind_key "action code"` gives that key to that row as a
press of it while the menu waits for the row's key: the wait started as start_bind_key starts it
(+3Ch the action, the cursor movie +10h off the scene [+30h], scaleform_callback 0x1FF899..0x1FF8A9),
then the key as on_keyboard_action gives one (process_key_input 0x2010E0, finish_binding 0x2015A0 when
it ends the wait), so the movie hears root.set_keybind or the game's conflict message shows, and
Apply saves it as any other. A wait already running, no scene, Esc's code (1), or an action or code
the tables lack gives nothing. `srp_unbind_key "code"` (the action selector's "no action") takes that
key from every row that has it as a conflict's accepted reassign does (assign_binding of "" for each,
0x1FF8E0). Each call answers the table. The keycaps' names the dictionaries
lacked (kSYSRQ PrtSc, kCAPITAL, kLWIN/kRWIN, kLMENU/kRMENU, kAPPS, kPRIOR PgUp, kNEXT PgDn,
kMULTIPLY, kDIVIDE) are in them now; the stock list shows them too.

**The match.** `on_keyboard_action` (0x25CD00) asks the binder for kind 1 (0x25CD5F) and switches
on actions 11h..19h (0x25CE1C, the table 0x25CF30); case 19h at 0x25CED1 (`mov esi,[esp+10h] /
cmp dword [esi+18h],0 / jz 0x25CF0D`) does nothing without the replay's movie (the handler's
+18h, the hud's +14h). The patch jumps there to `hide_ui_match`: with the replay's movie it goes
on at 0x25CEDB as before; without it, the hud movie ([[hud+8]+108h]+4, the hud the handler's
+4) is asked `root.interface_hidden`, and it and the player icons' movie ([[hud+10h]+108h]+4)
get `root.hide_interface(not that)`: each hides its root, which is its whole interface (the hud's
fps line, which the game put on the stage, is in the root's `_stageLayer`), the hud, the
crosshair, the minimap, the kits, the markers over heads, and goes on running, so what
happens meanwhile (kill feed, messages) plays out unseen. The kits before the start and after a
death too; the start, a death and a respawn keep the state (the owner, 2026-10-24). A new match
starts shown: the movies are the last match's, and `initialize_match` (0x234880) invokes the hud
movie's `root.reset` at 0x234AE8 (ebp the hud), which shows the hud; the patch calls
`hide_ui_reset` there, which invokes it and gives the hud and the icons
`root.hide_interface(false)`. The hud's
screen effects stay: their container (`add_effect`'s blood, drips, the grenade's flash) is on the
stage below the root, placed as the root is scaled, so hiding the root leaves it. The key is not taken (0x25CF0D, al 0), as in the original. Not the game
world's own `show_ui` (0x1F95F0, slot 8 of its vtable 0x9FC4F4, its state +0A0h; the activation
shows the ui with it at 0x1F8476, the deactivation hides it at 0x1F96D1), which the first build
used: the movies it hides (+204h and +20Ch) stand still, and when shown they played everything
that came meanwhile at once (the owner's test of 64ce3ce7).

**The lobby.** `lobby_menu::on_keyboard_action` (0x26CB80) asks the binder for the lobby's
actions (kind 2) at 0x26CCD2 (eax the binder, edi 2, esi the key); the F keys never reach the
lobby movie (its DIK-to-Flash key map, made at 0x1FDF20, has none). The patch calls
`hide_ui_lobby` there: the lobby's own lookup first, as before; when the key has none, the binder
is asked again for kind 1 (its answer's toggle in a place of ours); `toggle_replay_ui` invokes
the lobby movie's `root.toggle_interface` and the key is taken (the return goes to 0x26CCAE, al
1, as after a key the movie typed: the movie never gets it). The movie hides every shown child of
its stage, so no click lands on the interface and the camera turns and zooms (`get_mouse_over`
false); the same key, any key the movie gets, Esc (`has_active_window` true,
`close_active_window`), a match found, its loading or the results show it again. While the movie
answers `root.interface_hidden` true, any other key returns to 0x26CDD2, which hands it to the
movie and returns 0: no action of the game acts on it (the window keys C, I, S, F, O, and F6,
which presses Play at 0x26CDA2). The movie shows the interface and takes that key's press and
its release (`LobbyMenu.onHiddenKey`, `onHiddenKeyUp`: a message hidden with the interface acts on
Enter's release). F keys other than F11 (the movie never gets them) do nothing then.

All three in the arena's block `hide_ui.code`, the controls in `hide_ui.data`
(`hide_ui_026g.asm`), with the late join; `get_binded_action` and Invoke through the engine
library (`engine_binded_action`, `engine_movie_invoke`); no state of its own (the movies keep it). No base relocation under the sites (0x25CED1 ten bytes, 0x26CCD2 and
0x234AE8 a `call` each); nothing aims inside them (the switch's table aims at 0x25CED1, the
jump's own first byte).

Rendering and input only; no row in `../crates/session/src/v026g/simulation_changes.tsv`.
`../docs/notes/client_patch.md` section 3.54.

Checked: `selftest_026g.py` check 62 (the action's entry, the switch and its case, the kits'
call, the lobby's call and its taken path, the block's code, exits, calls and data; the movies'
interface their root: in each movie's own sources no layer is added to the stage but through the
root's `_stageLayer` (the lobby's every former stage layer listed; the hud's one stage child
beside the root the screen effects), the right-click menu closed only when open, the lobby's
`enable_element` moving the corner's exit and settings buttons into `_overlay`'s `_corner`
(above every modal, inside the root; the exe's lobby state promoted them to Scaleform's topmost
level with it, drawn whatever their parents), the item cards in `_cards`, the tutorial's private test
functions gone; the movies' functions) and the call shapes (0x26CCD2 and 0x234AE8
CALLEE, `ret 4` and `ret 10h` as their models; 0x25CED1 JUMP); `check_hide_ui_026g.py` (Unicorn): the case 19h with and
without the replay's movie, the hud movie and the icons', the interface hidden or shown (16
cases): `root.hide_interface(not hidden)` to the hud and the icons exactly without the replay's
movie with the hud's, every case at the original's 0x25CEDB or 0x25CF0D with its esp, ebp and
stack; the lobby's call with the game's own
get_binded_action on a binder of the action table's descriptions (F11, C, F, W, H, F6, Enter,
with and without the movie, the interface hidden or shown, 28 cases): `root.toggle_interface`
and the key taken exactly for F11 with the movie; the interface hidden, every other key to
0x26CDD2; shown, back with the original's answer and toggle; the options' controls with the
game's own game_options functions (GFx objects, the strings' look-up, buffer_string's printf and
the CRT's sscanf_s stubbed): the list sent to the movie is the original's 40 rows and a 41st
(19h, its label, group 2, type 1), the keys read from the binder the original's 40 and (19h, kF11),
a key kF9 set for 19h kept in the 41st row (the original keeps it in none), the accept runs
`bind toggle_replay_ui kF9` (the original's nothing), the binder's own bind binds it, its save
writes `bind toggle_replay_ui kF9`, and that line read back binds it again. The lobby movie builds from source
(`tools/actionscript/flash_tree.py`). **Not run in a game.**

### 65. Blackout: a battery match with no interface, the players' markers on Tab (a prototype; the next release's revision)

The owner's ask (2026-10-24), its rules: `docs/notes/blackout.md`; client_patch.md section 3.58.
The Rust module `patches::blackout` (`rust/patches/src/blackout.rs`; its hooks, names only,
`blackout.toml`; `../docs/notes/rust_patches.md`), six `lohook`s at sites of its own, so no
other patch is touched and patch 63 (team damage, 0x1F0F30) and Research's markers (0x23B207)
land beside it unchanged:

- **The flag.** srp's block after the static info's squads ("SRPX", tagged entries; tag 2, one
  byte 1: Blackout on battery maps), read from the reader's cursor after each call of
  match_options::deserialize: `static_info.options_read` (0x27B92D: ESI the options, the reader
  at EBP-2Ch) and `replay.options_read` (0x1F0971: the options at [esp+40h], the reader at
  esp+14h). The options' +57870h holds "SRBO", else zeros; the patch keeps the match's flag.
- **The interface.** `player_icons.update_start` (0x23AA10, each frame): the hud movie
  `root.force_interface_hidden(flag)` (its root hidden but for the pre-match countdown and, while
  Tab is held, its Tab view: HUD.as; since 2026-11-09 the Tab list among it, by names only, with its
  map and row menu) and the player icons `root.force_interface_hidden(flag)`
  (forced: the objects' markers hidden, the teammates' kept as in a plain match), each told at a
  change of the movie or the state, again while a movie does not take it. Forced, the movies'
  `hide_interface` does nothing (patch 62's F11, a match's reset).
- **Tab.** `keyboard.tab_state` (0x25CD2C, BL Tab down): Tab's state; in a Blackout match BL
  cleared, so the key goes on as with Tab up (the game's Tab test at 0x25CD39; patch 58's kit keys
  at 0x25CD41); show_player_list (0x2384C0, called at 0x25CD34 with the byte stored before) still
  gets Tab, so the hud's list flag (+0BAh) and patch 86's cursor are a plain match's. The Tab map's
  objects need nothing of this patch: update_ui calls update_minimap_objects (0x238530, the marked
  batteries as "artifact") whatever the interface shows. The player's input is the game's, Tab or not, as in every mode (2026-11-11; before, Tab
  held blocked the acts and, after 200 ms, the moves at `input_builder.end` 0x2421B0, now patch 78's
  site alone).
- **Teammate names.** `player_names.visibility` (0x1F2F10) keeps the native Alt/crosshair
  decision, except that Tab in Blackout shows names for the local team (teams 0 and 1).
  This runs after the native life, visibility and projection checks. Enemies, spectators
  and other modes keep their native decision. Releasing Tab uses that decision again;
  each match options read resets the held key. The native cache marks changed names dirty.
- **Nothing a match computes:** no `simulation_changes.tsv` row.

**Checked:** `selftest_026g.py` check 65 (the sites' bytes, the entries the hooks jump to, the
crate's block and state); `check_blackout_026g.py` (Unicorn, from the game's code before each
site, the original beside): the options read on nine blocks for both reads; the feed over
sixteen frames; Tab and the input; names across modes, teams, native decisions and cached
visibility, including a new match resetting Tab. `cargo test` in `rust/`; `../scripts/blackout-kits/check.sh`
(Ruffle: the hud's Tab view and kits, the Tab list kept with them by names only, its row menu and
its map's marked battery, the player icons' states); `check_tab_cursor_026g.py` (Ctrl's cursor in a
Blackout match). **Not run in a game.**

### 66. Voice chat in a match (not released)

The owner's ask (2026-10-23; the answers and the later asks of 2026-10-25). The rules and the
wire: `../docs/notes/voice-chat.md`; the DLL: `../client-voice`; the relay: srp's
`match-server/src/v026g/voice.rs`.

**What 0.26g has.** The sound tab's four voice controls (`s_chat_volume`, `s_use_microphone`,
`s_mic_sens`, `s_ptt_button`) are bound by name and no variable of those names is registered;
the action `ptt` (47h, kind 8, the chat keys, default P) is listed in the options and saved and
nothing reads it. No capture, no codec: `skhid_voice.dll` (Rust, libopus, waveIn/waveOut,
UDP) is loaded at the first match with `LoadLibraryA` (the exe's import), its version asked;
without it, or of another version (unloaded), voice is off.

**The sites** (names-only `voice.toml`, eleven lohooks; safe `voice.rs` over `vostok/voice.rs`):
- `configs.start` (before user.cfg): `s_chat_volume` (`ConsoleFloat`, 0..100, the
  float slider's steps are 1.0; `s_mic_sens`, the stock "Microphone sensitivity", was registered
  too until 2026-11-16: the listeners' games level every speaker now, the slider is hidden and
  names no variable again), `s_use_microphone` and `g_hide_spam` (the gameplay tab's dead
  option 5, "Hide spam", now "Disable voice chat") (`ConsoleBool`), `srp_voice_mutes` and
  `srp_microphone` (`ConsoleString`); saved in user.cfg;
- `match_client.connect` (0x27A1B0 at its start: the host, the port, the session; a replay's match
  client has its own connect, 0x122350): the DLL loaded once, told the options, no mutes and no
  radio, then `sv_start(host, port + 1, session)`;
- `game_world.finish` (on_finish_match 0x1F96F0, EAX the world) and `game_world.deactivate`
  (on_deactivate 0x1F9520, ECX the world): push-to-talk let go, `sv_stop`, the hud's list emptied;
- `game_world.after_move` (every frame of a match): the options to the DLL on a change, the muted
  places, how much of each talking speaker is behind a wall (three lines of the level's ray between
  the two heads: voice-chat.md, "Behind a wall"), how each place is heard on its two channels (`sv_hear`: its radio when it is a teammate,
  in a free-for-all any player, wherever it is; its 10 m voice, both alive and nearer than 10 m,
  plain in the world, its gains in the
  two ears the engine's own pan of a sound at its place, `sound_scene::calculate_3d_pan` 0x57D70,
  times a gain by its distance) and the
  hud's `root.srp_voice_talking(name, side, ...)` on a change (side `"mate"` or `"opponent"`); a push-to-talk whose key or button is up
  (user32's GetAsyncKeyState: the numpad's keys by either key NumLock gives, NumLock and Pause by
  their own, a button by its VK_*BUTTON) or with the game out of focus is let go;
- `tab_cursor.key` (before patch 86's) and `game_world.mouse_key` (0x25CF70, on_mouse_key_action
  past its keyboard ask and patch 31's jump: ESI the handler, ESP+14h the button's key, +18h its
  kind, 0 press, 1 release, 2 held): the binder's chat keys (kind 8), down and up, on a
  key or a mouse button, are the three push-to-talk keys (the owner, 2026-11-16: "two voice buttons
  one for 10m one for radio"; 2026-12-07: "let's add all radio voice button"): 47h, `ptt` (P), the
  radio's (the team's; in a free-for-all everyone's), 37h, `ptt_nearby` (O), the 10 m voice's
  (everyone near hears it), and 5Bh, `ptt_all` (I), the radio to all's (both teams, at any
  distance; a row of patch 149's moved action table, kind 8; ../docs/notes/voice-chat.md, "A key
  to all"). 37h is the
  action table's entry 0xA74E10, `serialize_player_state` (kinds 5, a debug action whose console
  command does not exist), renamed and made kind 8, its default key kept (its row in patch 149's
  moved action table, `item_hotkeys_026g.asm`). Their
  Controls rows are the game group's and can be set (patch 62's `controls`: `ptt`'s moved, rows of
  its own for `ptt_nearby` and `ptt_all`);
- `hud.callback` (after patch 86's): the Tab list's player menu asks `srp_voice_menu(place)`
  (answered `root.srp_voice_menu(place, offered, muted)`) and sends `srp_voice_mute(place,
  "1"|"0")` (answered `root.srp_voice_mute(place, done)`): "Mute voice" / "Unmute voice" after the
  chat mute's entries, for a teammate whose voice id the relay sent;
- `options.callback` (after patches 79, 83 and 112), `game.tick` (after the music, the packets and
  the two reports) and `options.deactivate` (after patch 113's): the options' microphone test,
  below; `options.callback` also the Microphone list, below.

**The microphone test** (the owner, 2026-11-14: "you press button, it records for 10 seconds, then
plays it back"; `voice-chat.md`, "Microphone test"). The sound tab's "Test microphone" button
(`flash/main_menu`, `SrpMicTest.as`), in the lobby or in a match: the DLL records the microphone
through a transmission's path, plays it back as a teammate beside the player would hear it, and
is idle again; nothing of it is sent or kept. The DLL owns the test (ABI 3: `sv_test_press`,
`sv_test_stop`, `sv_test_state`; with no match a worker of its own). The exe passes it on: the
tab's ask `srp_mic_test` is answered `root.srp_mic_test(text)`, the button's text; with the
"Voice chat" slider's steps it is a press; every frame the button is told its text again when the DLL's
state or its second changed; the test is stopped when the Settings window closes (the movie says
`stop`) or changes tab, when the main menu closes (a match's loading and its end too) and at a
match's connect. The DLL is loaded when the
sound tab is first shown, if no match loaded it.

**The Microphone list** (the owner, 2026-11-14: "did we create selector for microphone?";
`voice-chat.md`, "Microphone"). The sound tab's list (`SrpMicrophone.as`): "Default" (Windows'
default recording device, as before), then each capture device by its whole name. The DLL lists
them (ABI 5: `sv_microphones`, WinMM's devices by their endpoint IDs, named through MMDevice on a
thread of its own) and opens the chosen one (`sv_choose_microphone`; found by its ID at each
opening, the default when it is not there). The exe passes it on: `srp_microphone` (the tab shown,
the list pressed open) is answered `root.srp_microphone(label, default, shown, id, name, ...)`;
`srp_microphone(id)` (empty: the default) is Apply's pick, kept in `user.cfg` as
`srp_microphone` and told to the DLL, which is told the saved one as it is loaded. A pick takes
effect at once (the owner, 2026-11-14: "does microphone chooser work when you switch mic but not
apply it? — it should"): `srp_microphone_use(id)` tells the DLL a pick, not saved, and
`srp_microphone_use` with nothing (Cancel, leaving without Apply) the saved one again. A saved
device not there is shown as Default and stays saved.

**Who is talking**, as 0.69's hud (`VoiceChatTalkingPanel`): a row per player heard talking (a
teammate, an opponent near), and the player's own while its microphone is sent, at the right edge
under mid-height, a light-blue speaker (an opponent's pale red) and the name, the newest on top; a name fades over 1 s, 0.5 s after its player stops (`flash/hud`
`VoiceSpeakers`). The muted are not shown.

**Muting** is the Tab list's player menu only (the owner, 2026-11-09: a "mute the last speaker"
key was removed, the menu does it); the action table stays the game's.

**The mutes** are srp's voice ids (ROSTER, type 90h: a hash of the account with a server key;
names can change hands), kept in `srp_voice_mutes` as eight hex digits and `|` each (56 at most,
the oldest go first), read once a match: a record that is not 8 hex digits, or a repeat, is left
out and logged.

**Texts** in `localization/*.tsv`: `st_hide_spam_option` ("Disable voice chat"), `st_ptt_action`
("Talk on team radio"), `st_ptt_nearby_action` ("Talk nearby"), `st_ptt_all_action` ("Talk to all"), `st_srp_hud_voice_*` (the Tab menu's entries and lines), `st_srp_mic_test*` (the
microphone test's button), `st_srp_microphone*` (the Microphone list).

Checked: `selftest_026g.py` check 66 (the sites in the original, the eleven hooks in the build, the
game's ptt entry unchanged, the entry 37h the debug action in the original and `ptt_nearby` of kind 8 with its key in the build, the main menu's `srp_mic_test`) and check 62 (the Controls rows: push-to-talk's in the game group, its
key settable, the 43rd), `check_hide_ui_026g.py` (the list sent to the movie, the keys read from the binder), `cargo test` in `rust/` (the
mutes' text, malformed records, the 10 m voice under 10 m with the pan it is given and its fall by distance, silent from 10 m and for the dead, a mate's radio anywhere and an opponent's never, the keys a held input is polled by,
the microphone test's press and texts, the Microphone pick's text and the list's shown pick), `check_voice_pan_026g.py` (Unicorn: the original exe's calculate_3d_pan as the patch calls it: its law, what it reads and writes), `scripts/mic-test/check.sh` (Ruffle: the button and the Microphone list).
Played locally 2026-11-11 (two games under Wine, one microphone): talking and hearing in a team.

### 67. The kill feed shows a kill through a wall, by a ricochet and by pain (the next release's revision)

The owner (2026-10-25): "when a character is killed from pain, the character should get <weapon>
<white painkiller> icon"; "when through a wall: <weapon> <wall shot> icon (available in last
patches)"; then yes to retail's ricochet icon. The rules: `../docs/notes/kill-feed-icons.md`;
the evidence: `client_patch.md` 3.55.

**The flags.** A death makes a kill event in every game's simulation:
`base_player::generate_killed_event` (0x2DA170, the victim in esi, the killing bullet or 0 in
ebp) writes the victim, the killer, the weapon's icon and the cause icon (+4: 1 headshot, 3 no
killer) into an event node whose first 12 bytes its allocation zeroes. The patch
(`kill_feed_event`, called at 0x2DA3D1 in place of `mov [eax+4],bl / mov edx,[esi+120h]`)
writes the cause icon and, in the node's +5, the flags. For a bullet, someone else the
killer (the cause icon not 3) and no melee hit, retail 0.69d0's rules for its `ricochet_icon` and
`penetration_icon` (its exe: the hit carries the bullet's segments and reflections,
generate_killed_event sets ricochet for any reflection, else penetration for segments, neither
for a melee hit or no other killer; any pierced object or player counts; the melee flag is
generate_killed_event's own, `[esp+14h]`): 4 when the bullet
reflected before this hit (its reflections, +88h, not 0), else 1 when it went through something
(its trajectory's segments, +84h, which each pierce and each reflection adds one to, not 0).
And 2 when the victim's pain pool is empty and its body and head pools are not (the damage
model's parts by name, 0x2E58B0, health +0A0h; one hit emptying pain and body or head together
is a death by damage). All are the simulation's own state, alike in every game; nothing else is
written.

**To the movie.** The hud's event handler (0x23B5F0) pushes the node's byte +4 as
`on_player_killed`'s fifth argument; at 0x23B6F0 it pushes the word (`KILL_FEED_ARGUMENT`), and
on_player_killed reads the first byte alone for extra_icon (0x2380EA). `kill_feed_row`, called at
0x23814F (after extra_icon, before mastery_icon), sets the description's `penetration_icon`,
`ricochet_icon` and `pain_icon` (GFx ints, 0 or 1; 0.69d0's names for the first two) the way the
function sets its own members, then does the site's two moves.

**The movie.** `CombatLogItem` shows `CombatLogWallIcon` (0.69d0's `icon_penetration.png`),
`CombatLogRicochetIcon` (0.69d0's `icon_ricochet.png`) and `CombatLogPainIcon` (a white
lightning bolt for pain shock, drawn) after the weapon and before the cause icon, for a kill or a
suicide row, in 0.69d0's order; the build adds the three bitmaps (`../flash/hud/bitmaps/`, made
by `../scripts/kill-feed-icons/make_icons.py`).

**Checked:** `selftest_026g.py` check 67 (the sites' original code, the hooks, no relocation under
them and no branch into them, the code the link's, its one jump into the game the part lookup;
the movie's row); `check_kill_feed_026g.py` (Unicorn): the event from 0x2DA3AD to its queueing
in 26 cases (a bullet death, a pain death, one hit emptying pain and body or pain and head
together (damage, not pain), a headshot through pain, pain all but empty, a toxic death, through
a wall, a ricochet, pierces and a ricochet (the ricochet only), a ricochet then a pierce, a
ricochet to pain, a ricochet with no killer (none), melee hits with a straight bullet, with
segments and with a reflection (none) and by pain (pain only), through another player,
a wall with no killer, a headshot through a wall, a wall and pain, no bullet, no damage model,
the parts in another order, no head pool) with the game's own part lookup: the node the
original's but +5; the handler's five arguments; the row's members (penetration_icon,
ricochet_icon, pain_icon, then mastery_icon) against the original's mastery_icon alone, with the
registers and the frame as the original's. **Tested in game by the owner, 2026-10-25** ("works nicely"); the explicit melee test (the event's melee flag) came after that test and is checked with Unicorn only.

### 70. The baked camouflage and decal textures are kept, and baked or loaded once while asked for again (the next release's revision)

Players' short freezes in matches at a steady frame rate (2026-10-25, revision 33). The rules:
`../docs/notes/baked-textures.md`; the evidence: `client_patch.md` 3.57.

**Why.** The camouflage/decal baker draws an item's camouflage and decals into textures and
saves them as `user_data/streamed_textures/<name>.dds`; its list of what it saved lets a later
query load the file. Stock, the game deletes the folder at its start and its exit (`game::game`
0x1E9455 and `game::exit` 0x1EC832, SHFileOperationA FO_DELETE), and the list lives in memory
only. So every game bakes every item it sees, in a match when a player with an unseen kit comes
in: 5 to 30 ms each (bake, compress, CRC, save), a burst of 6 to 50 back to back. A texture goes
into the list only when its bake is done, so the player objects of one player (one for each of
three kits, often wearing the same items) bake the same textures 2 or 3 times: the owner's first
match baked 115 textures into 62 files. Revision 32's starter kit (#400: three kits wearing the
same items for every new account) makes each newcomer cost three times the same bakes.

**The patch** (with the late join; the Rust patch bake_cache, `rust/patches/src/bake_cache.rs`
and `.toml`, over `vostok::baker`, `::files` and `::crc32`; seven lohooks):
- `game::game` before its delete (`lea eax,[esp+470h] / call 0x1E8DA0`, the lohook at 0x1E944E,
  `on_game_start`; it goes on past the call, 0x1E945A). The folder is
  deleted only when its stamp `srp_baked_textures.txt` is missing or names another bake format
  (`BAKE_FORMAT`) or other game data: a fingerprint of the files of `resources.db`'s patches that a
  bake reads (models, material instances, textures, shaders, camouflage and decal items), from each
  patch's file table (`bake_cache/inputs.rs`); then it is made again and stamped. So a release keeps
  it unless its patch has such a file. The format is 2 since 2026-11-11 (a weapon's bake without the
  camouflage's weave); revision 54's stamp, before formats, was format 1's and is no stamp now. Otherwise each
  whole DDS in it (DXT1 or DXT5, the file as long as
  its header says) goes back into the baker's list with CRC 0, at most 3 GiB less 128 MiB of them
  (512 files and 896 MB until 2026-11-12); the rest are deleted. `game::exit`'s delete (0x1EC832) is a 5-byte nop (`BAKE_CACHE_KEEP`).
- The folder holds 3 GiB, not 1 GiB (2026-11-12; `on_game_start`, and remove_unwanted_files whole in
  Rust, 0x131F90, `on_trim`, its exit the function's own `ret 4` at 0x132639). 1 GiB is about one
  20-player match's bakes (0.9-1 GB, ~500 files), so a game let go of one match's files to keep the
  next one's: the owner's game of 2026-11-12, its folder kept, baked 415 textures and deleted 295
  files in 28 minutes. Two things stood in the way of a larger number in place of the game's
  `40000000h` (0x131FF2):
  - the list is 1024 records inside the baker (+23Ch), about 2 GiB of files of 2 MB, and its
    push_back (0x132640, its fatal assertion `buffer overflow`) writes the 1025th past them, over
    the list's bytes (+4923Ch). The list has no limit of records here: a full list
    moves into pages of the patch's own of twice its room (begin, end, capacity at +230h; the
    storage's address is only in the baker's constructor 0x12CCE0, every other use is through the
    three pointers: 0x12F3DB, 0x131B8D, 0x131ED0, 0x131FA6, 0x132267), each record copied with its
    path's buffer_string pointers into its new self; the storage before is kept (the baker's own, or
    pages: less than the list's room in all). Its one push_back is process_compression's 0x12F3F2,
    and the trim is called 13 bytes after it (0x12F405) with no branch between, so the trim grows a
    full list for the next bake, and the start's kept files grow it as they go in. Without pages a
    full list lets its oldest record go (the trim), as before;
  - the game's walk (0x132290..0x132629) lets go of every other record from the oldest on (after
    an erase it steps over the record that took the place) up to the list's end as it was before
    the first erase, so past half the list it reads records no longer there. The trim here: while
    the list's bytes are over the limit, or the list is full and could not grow, the oldest
    record with no load under way goes (its file deleted, DeleteFileA of the folder's physical path
    kept from the game's start; the list's last record takes its place: the game's look-ups are by
    path, 0x131ED0 and 0x131B8D, and its own trim sorted the list). With less than 50 MB free on the
    folder's drive the limit is 50 MB, the game's rule (GetDiskFreeSpaceExW of the drive's root; the
    game asked the folder itself, converted to wide characters). A line a second goes to
    `srp_patches.log` ("the oldest baked textures let go: N; the folder holds M MB in K files").
- check_loaded_baked_texture's CRC compare (0x131C90, `on_check_crc`): a record of CRC 0
  takes the CRC of the bytes loaded, so a kept file is used; then stock rules apply.
- translate_query before its look-up (`lea edx,[esp+1B8h]` before `call 0x131ED0`, 0x12D4C5,
  `on_lookup`). The first
  query of a path owns it. A later query of the path while it is under way waits: it leaves
  translate_query by its own end (0x12D42D), with no look-up, no bake and no load, and holds a
  reference to its model instance.
- When the owner's texture is made, process_compression (0x12F194, a bake) and
  on_baked_texture_loaded (0x12DDB9, a load), after their `call 0x420789` (`push eax / mov
  eax,108h`; `on_baked` / `on_loaded`). Each waiting query gets the texture in
  its surface's slot, a resource as on_baked_texture_loaded makes one, and finish_query with
  success. This happens only if the texture is in the owner's slot.
- A bake's texture and its file (2026-12-10; `baked-textures.md`, "A bake's texture streamed with
  no file behind it"). create_texture_from_memory (0x3BD030) puts a baked texture on the texture
  streamer (+2Dh), which drops its mips when it is far or the pools are full and loads them again
  from the file by its name (process_streaming 0x154875); a failed load is dropped (0x154C30). A
  bake patch 121 used and did not save (its saves at their bound) has no file, ever: its texture,
  once dropped, stayed blurred ("cook of 'user_data/streamed_textures/<name>.dds' [class 5]
  failed", the owner's logs: 1105 since 2026-10-20). A saved bake is listed (push_back 0x12F3F2)
  before its file is written and mounted, and its save destroyed (~save_descriptor 0x10A050) only
  after. Now, right after the push_back (`bake.free` 0x12F3F7, after patch 121's hook there,
  `on_listed`), the texture comes off the streamer (+2Dh 0: it keeps the mips it was made with).
  With a save and a texture, it is held (one reference) and every query of its path gets it in
  `on_lookup`, as a held texture, until its save is destroyed (`save.freed` 0x10A050, after patch
  121's, `on_written`); then, at the list's next look-up or listing, on the list's thread, it goes
  back on the streamer as it was and the reference is let go. A bake with no save, with no
  texture, or with the 288 entries taken, is not listed (its record goes with its bytes; patch
  121's `bake.free` did this until then), its texture stays off the streamer, and the next query
  bakes it. So the streamer reads only files that are there, and the list names only files
  written, or bakes held.
- finish_query's entry (0xF0D00, `on_finish`; its exit is the function's own `ret 10h` at
  0xF0E6C). An owner that ends any other way
  (an error, a requery, a texture not in its slot) has its waiting queries made again
  (translate_query) after its own finish. Any other query goes straight to the function. An owner
  still listed after 10 s (GetTickCount) is taken over by the next query of its path, its waiting
  queries with it.
- A texture loaded from the folder is held for the game (one reference more; at most 256 of them and
  256 MB of their files, the least used let go). A later query of its path (a respawn rebuilds the
  player's model: the owner's log read one player's armour again at every respawn) gets it at once in
  `on_lookup`, with no file read, no CRC and no new texture, and leaves translate_query
  finished.
- The game's CRC-32 step (0x42050: a byte a step through the table 0x1C210 makes, polynomial
  04C11DB7h reflected), which every bake runs over its whole DDS (process_compression 0x12F340) and
  every load over the file read (0x3C0FF0), 1.4 to 5.6 MB each (its start 0x42050, `on_crc_step`;
  its exit the function's own `ret 4` at 0x4207E): the same value, 64 bytes a step folded with
  PCLMULQDQ where the processor has it (CPUID), else eight bytes a step (slice by 8, tables from
  EDB88320h, made at build time); the registers as the
  original leaves them. Measured on the owner's game, the CRC was most of a bake burst's stall
  (16:37:47, 0.4 s); here 0.48 instructions a byte folded, 3.25 sliced, against 11.
- The stamp is written only when no `.dds` is left after the delete (one held open by another game
  is not deleted): otherwise the next start deletes the folder again.

Textures only; games with and without it play together. Sites (lohooks, JUMP): 0x1E944E,
0x131C90, 0x12D4C5, 0x12F194, 0x12DDB9, 0xF0D00, 0x131F90, 0x42050, and patch 121's 0x12F3F7 and
0x10A050 (shared, after its hooks); no base relocation under them, no branch
into them (each span branch-free: main's lohooks replay it).

**Checked:** `selftest_026g.py` check 70 (the sites' original code, the generated lohooks at
their sites and exits, the nop, no relocation or branch inside). `check_bake_cache_026g.py`
(Unicorn) runs every
site from the game's code on the game's own static baker:
- the folder, with made-up patches of the game data (their file tables): kept and back in the
  list (the baker's own 1024 records), a file cut short deleted; 1500 kept files all in, the list
  moved into 2048 records of pages; kept by a release whose patch has only
  item stats, deleted and stamped anew for a patch with a texture, a decal item or one that cannot
  be read, another format, a stamp of other bytes, no stamp (revision 54's and 53's are none),
  or no folder; no `resources.db`:
  deleted, not stamped; the fingerprint the same as the check's own (Python) of the tables; the
  original deletes it every time;
- the game's own check_loaded: a kept file's first load is used and takes the CRC read;
- the look-up: the original bakes twice; the build makes a second and third query wait, and lets
  another path, another type and a 17th query go on;
- the texture made by a bake and by a load: given to the waiting queries;
- an owner's error, and a texture not in its slot: the waiting queries made again;
- an owner listed for over 10 s: taken over by the next query, which serves the waiting one;
- a held texture: a respawn's query gets it at once with no look-up; past 256 MB the least used
  goes;
- a folder whose delete leaves a file: not stamped;
- the trim from the function's entry: records of 3 GiB stay; 5 MB more and the oldest record with no
  load under way goes with its file, the last in its place; less than 50 MB free on the drive: down
  to 50 MB, the loading record left; a full list (1024, then 2048 records) moves into pages twice
  its room, every record kept in its order, the storage before untouched and not given back; with
  no folder known the same and no file deleted; with no pages to be had the oldest goes; `ret 4`, ebx, esi,
  edi and ebp kept;
- the CRC-32 step against the original on 32 buffers of 0 to 10 MB from unaligned starts with
  random CRCs, on a processor without PCLMULQDQ (Penryn) and one with it (Westmere): the CRC and
  every register the same; 3.25 and 0.48 instructions a byte against 11;
- any other query's finish goes straight through.
**Not run:** a game.

### 121. The camouflage/decal bake does not wait for the GPU

A player's report (2026-11-05): with `streamed_textures` emptied, every player joining a room or
a match makes a hitch while their items bake. Stock, a bake reads its 2048x2048 target back
(blocking), uploads those 16 MB again as the compressor's level 0, and reads each of its 10
compressed levels back, blocking each time (`client_patch.md` 3.57, "The bake's GPU round
trips"). The rules: `../docs/notes/baked-textures.md`, "Bakes off the GPU's clock".

The first version (2026-11-05..07: 8 in flight, 8 queued, past them the stock bake, 2 finished a
dispatch) gave nothing in a match load (2026-11-08: 19 bots in live players' gear, ~800 bakes in
9-12 s): frames over 100 ms 7.2 s against main's 7.7 s, the longest ~1.3 s in both. 474 of the
768 bakes found no place and took the stock bake, which then waited behind the GPU work. The
second (2026-11-08) put a bake with no place off before its draw and made its query again
(finish_query's requery) once one was free; in the same load those requeries piled up and the game
died with "out of memory in arena 'resources helper allocator'" (2026-11-09).
The third (c00b9fe6c, the design below without its drain) completed no bake in a pass between bursts:
the bakes' thread is not the one that ticks frames and dispatches only while its callbacks come,
so a burst's last bakes stayed on the GPU until the next burst, up to ~65 s (2026-11-09).

**The patch** (the Rust patch `bake_async`, `rust/patches/src/bake_async.rs` and `.toml`, over
`vostok::bake_gpu`; nine lohooks of `sites_026g.tsv`):
- `bake.issue` 0x12EEA7: a place on the GPU, one of 8. With all 8 taken, the oldest bake is
  completed first, on the spot (read back, waiting only when the GPU has not done it, and its tail
  run), and the new bake takes its place: no bake waits for a place, is put off, or is asked for
  again. Level 0 a GPU copy of the target (copy2D into a DEFAULT texture), the compressor's levels
  drawn and copied to stagings (`compress_mip.readback` 0x11F754 keeps each staging, no map, no
  copy: the cursor counts places), the last copy flushed (ID3D11DeviceContext::Flush, as
  compress_mip flushes before each copy), the job's frame read once, process_compression left by
  its epilogue 0x12F561, its query not finished. No DDS memory is held. A bake whose compressor does
  not fit its DDS, or whose level 0 finds no texture, fails its query (logged, never tried again).
  The stock bake only after game::exit, for another thread's bake while the places are one
  thread's (logged), or for a frame this does not read (logged).
- `resources.dispatched` 0x1024FA, each dispatch: a pass on the places' thread (one completion at a
  time). The oldest bakes whose last staging maps with the no-wait byte get their DDS (mt_allocate
  then), are read back into it, and process_compression is called again: `bake.resume` 0x12EC57
  jumps to its tail 0x12F00B: the texture made from the DDS, its slot, patch 70's sharing, the
  resource, the save, the CRC, the record, finish and the "camouflage/decal cook" line.
  `bake.save` 0x12F2D8 gives the save a descriptor of the game's that owns that DDS (no copy);
  with no memory for one, EAX 0 (no save, logged; the game's make_save_descriptor would write
  through 0). At most 256 saves, 128 MB, wait to be written (`save.freed` 0x10A050, the descriptor's
  destructor, takes each off; 2026-11-09: MT at 99.3% after 458 bakes in 11 s, a crash); past
  either, the texture is used and not saved, its DDS freed at once (logged). `bake.free` 0x12F3F7
  keeps the DDS from the render allocator's free (whether the bake stays listed is patch 70's). Done bakes
  complete while the frame's 1.5 ms last (one at least; a bake completed for its place counts too);
  the rest in the next frames, oldest first. A bake the GPU has had 1 s is read back waiting
  (logged); one whose levels cannot be mapped, or that finds no MT memory for its DDS, fails its
  query (logged). That is on the thread that ticks frames. A thread that ticks none (or any,
  before the first frame) may not dispatch again for minutes: its pass completes all its bakes
  before the dispatch ends, waiting where the GPU has not done them (logged, a line a second, with
  both threads; the frame thread's dispatches log whose the bakes are).
- `engine.tick` 0x13CA0 (engine_world::tick's start, once a frame): a new frame's budget, and
  its thread the one that ticks frames. A frame with no tick for 100 ms (apc's wait loops dispatch
  without one) counts as ended.
- `game.exit_start` 0x1EC730 (game::exit's start, before every branch): every bake on the GPU
  completed waiting, on its thread (now, or at its next pass); later bakes are the stock ones.
- Types: the job and its stagings are one value (`Issued`), completed once (`complete(self)`); the
  job's query is finished exactly once (by the tail, or failed when the job is dropped); the size is
  stored once, in the job. Every value holding the engine's references or the immediate context's
  work is neither `Send` nor `Sync`: the shared state keeps it in a `vostok::ThreadBound`, which only
  its own thread reaches (dropped on another, it is leaked untouched). `compress` refuses unless no
  capture is under way, a completion unless none is. One transition for a bake on the GPU (`step`),
  one for a completion's tail (`Resuming::on`); the places change only through the table's methods.
- `engine_026g.py`'s call kind `com` calls ID3D11DeviceContext::Unmap and Flush.
- `vostok::log` writes a line at a time (the hooks log from several threads; lines came out cut
  and mixed in the 2026-11-08 run), up to 512 bytes.

Textures only; games with and without it play together. No base relocation under a site, no
branch into one (scanned in the original: rel8/rel32 jumps and calls).

**Checked:** `check_bake_async_026g.py` (Unicorn) runs process_compression from its entry, the
compressor's functions, map2D, the dispatch's end, engine_world::tick's start, game::exit from its
start, finish_query and the tail for real on a made-up D3D11 context: the original maps 1 + the
levels, blocking; the build issues with no Map and no MT memory (backend::reset once before
make_mips, a Flush after the last copy), polls busy with one no-wait Map, then allocates the DDS,
reads the levels into it, makes the texture from it, fills the slot and patch 70's waiter's,
finishes both, the save descriptor owning that DDS; late after 1 s; the device lost, no MT memory,
no save descriptor; a DDS too small and no level 0 (failed, no stock bake, not tried again); 16 on
the GPU, a 17th completing the oldest first on the spot (read back waiting, patch 70's waiter given
its texture) and issued in its place, an 18th completing the done oldest without waiting, the rest
at a dispatch, oldest first; another thread's bake the stock one while the places are this
thread's, then issued on its own thread once they are free; the bakes of a thread that ticks no
frames untouched by the frame thread's dispatch (logged) and all completed at its own dispatch's
end, waiting for the ones the GPU had not done (this case fails on c00b9fe6c); 256 saves not written
yet, then the 257th bake used and not saved, its DDS freed (fails on 712dc41e5), and a place freed
by the game's ~save_descriptor for the next; one completion a frame past the
budget, the frame ended after 100 ms with no tick; a done bake behind a busy one; game::exit
through 0x1051E0's failing branch (every bake on the GPU completed), then the stock bake.
`cargo test` covers the transitions, the places in the DDS and the thread-bound values.
**Not run:** a game.

## Not ported, not done

- The 0.21d mode 3 battery patch is not needed: 0.26g serializes the
  next-battery time. (Patch 9 above is another defect, 0.26g's own.)
- A defect of the client itself is known and not patched: an input with the
  "previous weapon" bit from a player who holds something other than its two
  weapons can crash every client of a match
  (`../docs/notes/match.md` §20).

## Language in Settings (patch 79)

The game language is a setting (`../docs/notes/language-option.md`). The Rust
`language` patch registers the console variable `localization` (a saved
string, so user.cfg keeps it) at game::on_configs_loaded's start; after the
file runs and before the dictionary loads it resolves the language once: a
registered `-localization=` (then saved as the choice), else the saved choice,
else the language of the Windows user locale (GetUserDefaultLCID, by its
primary language: `LANGUAGES`' last column), else English; the resolved one
is saved as the choice (the launcher's registry language is not read); the
engine's language string and C locale are set as a start with that flag sets
them. The main menu's Settings (Gameplay) call `srp_language` (a pick, or a
query): the patch saves a registered pick and writes user.cfg at once, and
answers `root.srp_language` with the two texts, the saved and the running
language and every registered language by its own name. The launcher's PLAY,
the replay start and the scripts pass no language by default. See
`check_language_026g.py` and `../scripts/language-option/check.sh`.

## Lobby scene by pick (patch 81)

The lobby's scene is the one the player picks in the lobby window
(`../docs/notes/lobby-scenes.md`): the player panel's lobby button (in the premium button's place) opens four cards,
the Room (`lobby_scene/camp_069`, the default), the Basement (the classic,
`lobby_scene/day`), the Bunker (`lobby_scene/stk2_bunker`) and the Hangar
(`lobby_scene/hangar_046`). The pick is kept in user.cfg as `srp_lobby`
(registered at game::on_configs_loaded's start in the site's chain after
patch 79's and patch 83's handlers; user.cfg written when it changed), and the start's query
asks its project in the classic's place (0x21E5CC). The four lobbies ship
with the game: a project without its camera track is a bug, logged in
srp_patches.log. Patch 45 takes the weapon's spot from the lobby project's `srp_lobby` table
(Round 6).

The window sends srp the pick (`3B` at 2 095 000 000 + id); srp keeps it
and sends it back in `0xA1` with the squad commander's (two bytes after the
squad; the stock reader stops before them), and the patch reads them
(0x2747C3, 0x2748BC) into its own pick (saved) and `Squad::{None, Led}`;
srp without a pick (the sign-in) is sent the saved one (the lobby client's
0x270070). In a squad the lobby is the commander's pick.

A change shows at once: at the lobby camera's tick (0x2840F2, after patch
45's flight) with another lobby wanted than the one shown, the scene fades to
black under every panel (the movie's `srp_scene_fade`, stepped a frame each,
the loading spinner on it), then the patch asks that lobby's project alone
and puts it in the old one's place behind the black: the project halves of lobby_menu::clear_resources and
on_render_scenes_ready redone with the game's own functions (the old
project's remove and static collisions, the track player's stop, the
release; the new one's vtable+0Ch, its track's effect through the emitter's
vtable, the insert and its collisions), the eye adaptation reset (the
engine's byte 0xAC914C) and the camera at its stock pose; six frames later
the black fades out. A project that fails behind the black is logged and the
black fades out over the lobby shown; a match entered during a change leaves
no black; once
game::clear_resources (0x1ED030) runs nothing is asked. One enum (`Scene`),
one transition function (`Scene::step`). See `check_lobby_scene_026g.py` and
`../scripts/lobby-fade/check.sh`.

## Medical consumable countdown (patch 77)

The Rust `consumable_activity` hook publishes the medkit class's current use-delay
and activity state to the HUD quick slot. Anesthetic, medkit and other medical
consumables display the native artefact-style countdown in ceiling seconds during
the actual effect, including after the last item in a stack is spent. During the
initial use delay the icon is gray with the native filled radial sweep, without
a numeric countdown. The sweep uses the skill-modified native activation delay. End, cancellation, death
and HUD cleanup clear the presentation; artefacts retain their existing display.
This is presentation only. See `docs/notes/client_patch.md` and
`check_consumable_activity_026g.py`; the Flash lifecycle check is
`scripts/consumable-activity/check.sh`.
A drug a bullet stopped (patch 84) shows its icon red for one second of the
local player's simulation clock, the last unit's too; a spent drug, a death and
the clean-up show none. The hook tells it by the timers set_active(0) leaves
and keeps only each quick slot's last seen state; no ActionScript timer.

## Weight slowdown indicator (unreleased)

The lobby weight number turns coral when carried weight slows movement and
stays red at the carry limit. Its native warning tooltip shows the weight's
movement and sprint-stamina penalties, including the selected kit's skills,
and explains when weight or Heavyweight prevents sprinting. This is UI only.
`weight_ui_026g.c`/`.asm` extend the existing weight callback from the same
player config and native profile evaluator. Before it, they send the movie the
selected kit's 68 player modifier floats (`root.set_kit_modifiers`: the skills),
which a weapon card adds while Alt is held (`docs/notes/alt-weapon-stats.md`). See the carried-weight section of
`docs/notes/data.md`, `check_weight_ui_026g.py`, and
`scripts/weight-ui/check_ui.sh` for evidence and targeted checks.

## Results screen without a loaded match (unreleased)

A match's results (0x97) reaching a game that has loaded no match (one started
anew and reseated into a match that then ended) crashed it: the screen's map
name, lobby_menu+313Ch, is NULL until a match is loaded, and translate_text
read it (0xF6C47). `match_stat_map_026g.asm` (the arena block
`match_stat_map.code`, a jump at 0x29ABE1) reads a NULL name as "": the screen
shows no map name. See `docs/notes/results.md` section 6, hazard 10, and
`check_match_stat_map_026g.py`.

The same NULL came from expand_text (0x1FEF90): a text's `{USE}` whose
action has no key bound (the key table 0x207BF0 finds no entry) translated
NULL at 0x1FF09D. That path is no longer run: patch 212 ("Keys in texts")
makes every `{NAME}` its action's key or `st_srp_key_unbound`'s text
("Pick up (unbound)"), as later builds (0.31a2 on) translate
`st_key_use_not_assigned` there. (Before it, `EXPAND_TEXT_UNBOUND` sent the
unbound `{USE}` to the empty path: "Pick up ()".) translate_text's 0x200 is
only a log line ("Too long localization string"), it truncates nothing; the
catalog check already keeps every text under 512 bytes, so it stays.

## Knowledge database link (unreleased)

The lobby's Knowledge database button opens `https://026g.skhid.link/wiki`
after the existing confirmation. `KNOWLEDGE_BASE` changes the fixed URL and
skips the old support-site path appends; the native browser call is preserved.
The wiki uses browser language selection. `check_knowledge_base_026g.py`
executes the original and redirected callbacks for every game language.

## Breakable lamps (patch 75)

Shooting a configured lamp replaces its model, removes linked lights and
cones (a lit alarm lamp's red ambient light and a kerosene lamp's flame too), and queues glass shards and sound once. State survives rollback,
late joins and replay snapshots; a new match restores the lamps. The content
covers 92 variants, including the v0.11/v0.21 imports. Legacy Vostok cones
are bound to their fixtures and aligned to their emitters.

The safe Rust `lamps` module uses typed config, geometry, history and project
views. One project registry owns renderer membership and native bindings.
`lamps.toml` declares generated hooks and runtime vtable copies; frame and
bullet hooks share ordered detours with ragdolls. There is no lamp C/NASM
code. Native Unicorn tests cover all authored maps. Details and test limits:
`../docs/notes/breakable_lamps.md`.

## The Settings' HUD group (patch 83)

The Gameplay tab's "HUD:" group (`../docs/notes/hide-hit-markers-scores.md`): five settings kept in
user.cfg: the hit marker list's `srp_hide_hit_markers` (`off` all, `hits` the kill's mark only, `on`
none: the checkbox it was wrote `on`/`off`), and off by default `srp_hide_scores`, `srp_map_names`,
`srp_minimap_names` and `srp_hide_crosshair` (the crosshair list's Hidden). The Rust `hud_options` patch registers the saved bools
and the list's saved string at
`configs.start`, answers the main menu's `srp_hide_*` calls and `srp_hud_texts` (the group's
texts) at `options.callback` (after patch 79's hooks there, sharing `vostok::settings` with it), and
tells the hud movie the five at `player_icons.update_start` (after patch 65's hook) when the movie
or a setting changes, and again after each match's or replay's options read (a new hud can be made
at the last one's address). The hud shows the crosshair's hit markers, the kill's only or
none, shows the Tab list as names
only, hides the crosshair, and shows the Tab map's names without Alt (Alt hiding them, patch
82). The stock quest progress and minimap controls are moved into the
group by the main menu alone. Interface only: no simulation change. `check_hud_options_026g.py`
runs the hooks from the game's code; `../scripts/hud-options/check.sh` the movies in Ruffle.

## Artefact score (patch 141, unreleased)

An anomaly's artefact scores 15 taken into an empty artefact slot, 5 with every
slot full (the owner, 2026-10-29; `docs/notes/artefact-score.md`). The game
counts event 5 for every artefact an anomaly gives; the Rust `artefact_score`
hook, before `artefact_container_core::use_execute` hands it over (0x31C810),
counts event 16 too when one of the user's artefact slots is empty, in the
user's place and kit cell, and tells the statistics' listener, as the game
counts one. srp weighs event 5 5 and event 16 10. A match's computation
changes: every client of a match needs it. `check_artefact_score_026g.py`
runs the hook from the game's site and compares it with the game's own count
of event 5 and `take_artefact`'s own slot search.

## Battery progress (patch 92, unreleased)

A battery's carriers earn 2 points for each 10 m the battery comes nearer their team's container
than it has been in its life, from the match's start or its last delivery, whoever carried it; the
points are held on the battery and paid when it is put into that team's container, to every carrier
at once, and dropped when the other team delivers it (the owner, 2026-11-01: the score ticking up
mid-carry told the enemy who brings a battery in; `docs/notes/battery_credit.md`). The Rust
`battery_progress` hook in `base_player::tick` (0x2DAAD3) holds the steps for the carrier's place
and kit; at a put-in (0x334CEA) the container team's carriers are counted 40 hundredths of event 6
a step and the statistics' listener told; each battery's life (its nearest band per team and the
held steps) is the patch's own state, begun again at start_match (0x334999) and at a put-in, and
saved after the record's own fields (0x334F66, 0x3350D0). A match's computation and the world's
statistics change: every client of a match needs it, and the server reads 3 bytes and 2 a carrier
more a battery. `check_battery_progress_026g.py` runs the hooks and the game's own serialize and
deserialize.

## Per-weapon counts (patch 165, unreleased)

The game counts a kill, a shot and a hit per place and kit and is told the weapon at each, which it
drops (`docs/notes/kill_weapon.md`). The Rust `weapon_stats` hooks keep a table beside the
statistics: per place, per weapon's dict id (at most 16 entries, the one of "no weapon known" among
them), the kills (and of them the headshots, those through cover and those by a ricochet), the
deaths with it in the hands, the bullets fired, the hits, the pain taken off enemies, the kills'
distances and the time it was held. Each count the statistics have too is made at their own call
and under their own tests (`on_player_killed` 0x26DA00, `generate_hit_event` 0x2DA10C, `on_fire`
0x2D7843), so a place's weapons add up to its record; the time held is a tick of 50 ms for what a
live player holds, at `base_player::tick` (0x2DAAD3, with patches 92, 109 and 111). The table
begins where the statistics' records are zeroed (their constructor 0x2F4BC1, the reset between
matches 0x2F4C31), is saved after their tail (0x2F5BD0) and loaded with them (0x2F5C83): a
rollback, a resync and a late joiner have it as every game does, and the match server reads it from
a trusted world into the match's result. A world without it leaves the statistics uncounted until
their next reset, and the game then writes none either: the worlds of an older game's match and of
its replay stay theirs byte for byte. What a match plays out does not change; the world's bytes
do, so every game of a match needs it. `check_weapon_stats_026g.py` runs the game's own on_fire,
generate_hit_event, kill call, constructor, reset, serialize and deserialize in both exes.

## Free for all (patch 142, unreleased)

A free-for-all (mode 8) gives each player a team of his own (srp: 4 + his place;
`docs/notes/ffa.md`), which the game's two-team respawn and hud code cannot carry. The Rust
`free_for_all` hooks (`docs/notes/client_patch.md`, "Free for all (patch 142)"):

- **Respawn.** The tick's batching (0x3168CE) puts a player of team 2 or more into the first of its
  two due vectors (it wrote past them on the stack). The tick's selection (0x3171DC, exit to its
  epilogue 0x317354) gives every such due player a point of the map's team-2 group (content edit
  ffa-1: 0.31's free-for-all points): each point is ranked by the squared distance to the nearest
  living player, a point given to another player at the same tick counting as a player; of the
  points that pass the game's own clear test (0x2F4800, with his own team) and have no given point
  inside their enemy radius, ordered by the squared distance to the nearest living player (those
  30 m away or more first, the nearer ones after, the farthest of them first), he
  chooses among the nearest max(3, ceil(pool x players / 10)) (players: the places in the match,
  the world core's `[rule+134h]+18FD8h`; all of them, in map order, in a match of 10 or more, or with nobody
  living; the owner, 2026-11-15, closer when few) using a wrapping u32 mix of match milliseconds
  and player place, modulo that count. Regular respawn intervals do not lock a player to a short
  rotation.
  With none safe, he chooses among the five best-separated points (or all on a smaller map). Nobody waits; clients and replays agree.
- **Never the last two** (the owner, 2026-11-15). Neither the pool nor the fallback offers a player
  the two points he last spawned at, unless the map has no other. Each place's last two point
  indices are saved after the respawn rule's bytes (0x316FB8) and loaded with them (0x317038), 40
  bytes in a free-for-all's world only, which srp-validate reads (the server, patch 87); a place's
  entry (0x316BC0) empties its own.
- **No ammo crates** (the owner, 2026-11-12/13): not the exe's. Content edit `no-ammo-crates-1`
  takes the crates out of the maps a free-for-all is played on; the zones' code is the original's.
- **The hud.** srp's block after the match's options holds tag 3, `kills_to_win` (u16), in a
  free-for-all only. At update_player_icons' start (0x23AA10) the hud movie is told
  `root.set_ffa_progress(own, top, target)` from the hud state the rules fill each frame: the kills
  of the place the hud shows, the most kills of the match's places, the target; at each change and
  again after initialize_match (0x234880).
- **The messages.** At the welcome's mark (0x23B36A) the dictionary's
  `st_start_match_welcome_message_8` with the target in it; at the end (a place at the target, or
  the time rule with no second left) `st_finish_match_mode_08_winner_message` to the viewed place
  with the most kills (at least one), `..._loser_message` to another, once.
- **The world check** (patch 87): a match with a respawn rule and no rule of a mode is a
  free-for-all's (srp-validate's mode 8).

Teams 0 and 1 are untouched. A match's computation changes (the respawns): every client of a match
needs it. `check_free_for_all_026g.py` runs the hooks inside the game's own tick batching,
select_respawn_points (300 random matches against its own model of the rule, 300 ticks of one
match with each place's last two), the respawn rule's serialize, deserialize and entry, the zone
functions' bytes (the original's), the options' reads, update_ui's welcome and update_player_icons' start.

## Hitting with the battery (patch 143, unreleased)

The melee key while carrying a battery strikes with it, two strikes in turn: the ram and the
shove (`docs/notes/battery-hit.md`). The Rust `battery_hit` (`vostok::battery`):

- **A swing and a recovery a strike**, states of the battery's own state machine. At
  `battery.logic` (0x2FA7E9, the cook's callback once initialize_logic made the take, carry and
  put) for each strike two take states (0x338940) of the game's allocator over the authored clips
  the cook loaded as the config's `states[3]` to `states[6]` (content `battery-hit-1.json`;
  scripts/battery-hit), 0.2 s (the gather and the drive) and 0.35 s (the follow-through and the
  way back), their kind the
  carry's (3), their vtable a copy of the take's with finalize and may-be-put-away ours; and for
  the shove a carry state of its own (the game's constructor 0x338BE0 over the
  carry's clips). Appended to the machine's list (3, 4 the ram's swing and recovery; 5, 6, 7 the
  shove's carry, swing and recovery); transitions: a carry -> its swing (a
  function-pointer functor whose function is ours: the carrier alive, the melee key down, not in
  the air; after carry -> put), a swing -> put and its recovery, a recovery -> put and the next
  strike's carry, the shove's the first carry (copies of carry -> put's and take -> carry's
  functors), each tried once its clip ended. So the strike that comes next is the machine's
  current state: no field of the patch's.
- **The strike**, a swing's finalize once its clip ended (the impact): the gun-stock hit's bullet
  (`emit_bullet` as 0x33AB50 gives it) of the carrier's slot-7 gun, else slot 10's, from the eye
  along the first of 15 rays over where the strike's battery lands (a fixed 5 x 3 grid 0.7 m
  ahead, the look first: the ram's around the look, the shove's a column to the right;
  each the game's ray test 0x75E20 as check_collision's, its requester a stand-in of
  the carrier's bullet owner) whose first hit is a living player's body, else along the look. Patch 108
  makes it kill. The gun is deactivated (no user, no posture)
  and the bullet reads both through it all its life (player_stance 0x2E43A0 at the constructor,
  the melee damage 0x2E1CF0 / 0x2E1C80 at every step and hit): four filtered lohooks at those
  reads (0x2E43A3, 0x2E43B9, 0x2E1D00, 0x2E1C99, called only for a null read) give the gun's
  player (its inventory's holder) and that player's battery's posture. Nothing is written.
- **The kill feed**: a lohook at `kill_feed.weapon_icon` (0x2DA3CB, generate_killed_event before
  it writes the event's weapon icon) sends icon 200 for a kill by a melee bullet whose gun's player
  holds a battery; the hud movie shows it as `CombatLogBatteryIcon`.
- **Put away**: the swing's +20h answers as the carry's (a dead carrier's battery may go).

The game's fsm runs, saves (the state's index, 3 to 7, then a take's fields or a carry's) and
loads them; srp-validate reads each. A match's computation changes. `check_battery_hit_026g.py`
runs initialize_logic, the site, the take's and the carry's constructors, fsm::tick (the two
strikes in turn), emit_bullet with the bullet's constructor, bullet::tick (its flight and a hit),
deactivate and a save and load mid-strike with the game's own code, and both in-game crashes as
controls in the original exe (needs Unicorn). The shove as it is now (raised into the view) is not played.

## Names on the Tab map (patch 82, unreleased)

While the Tab map is open and an Alt key is held, each player icon on it shows the player's name
(the owner, 2026-10-30; `docs/notes/tab-map-names.md`). The hud movie draws them
(`HUD.show_map_names`, the names from the Tab list's rows by place); the Rust `map_names` hook, in
`game_world::on_keyboard_action` with the input world's keyboard (0x25CD1C, before it asks for
Tab), reads both Alt keys' state and tells the movie `root.show_map_names` at each change. The
interface only: no simulation change. `check_map_names_026g.py` runs the game's own
on_keyboard_action, keyboard getter and is_key_down to past show_player_list in both builds.

## Tab list cursor and friend requests (patch 86, unreleased)

Ctrl pressed while the Tab list is held shows the hud's cursor (the kits'
own `show_cursor`, 0x23A930) until Tab is let go. The view and the mouse
buttons stop; the moves go on. That Ctrl press and its held and release
events are taken from the player, so it does not crouch. A right-click on
a row opens the hud movie's `PlayerRowMenu` with "Add to friends" and two chat mute entries. The
entry sends the lobby's own friend request (`4D` type 0, through
messaging_client::send_important_message 0x26AFB0) to that place's bare
name. The rules are in `../docs/notes/tab-cursor-friends.md`.

The Rust `tab_cursor` module has two lohooks of its own, and one more after
Blackout's at a match's options read (`static_info.options_read`,
`replay.options_read`, order 1), where the cursor state starts over:
- `tab_cursor.key`: the start of game_world::on_keyboard_action (0x25CD00).
  Its exit `taken` is the function's `ret 0Ch`, with AL 1.
- `hud.callback`: the start of game_world_ui::scaleform_callback (0x233D30).
  It answers `srp_player_menu`, `srp_add_friend` and `srp_chat_mute` itself;
  any other call goes on to the game's own dispatch.

The client's checks are the lobby's: never the account's own name or a
friend's; five requests at once, then one every 10 s; and the lobby
connection up, as the lobby's senders check it. A chat mute
(`../docs/notes/chat-mute.md`) is the lobby menu's own `49 05` (kind 254, the
mode), sent by lobby_client::comment_about_user (0x274470): never the own
name, one of the three choices that changes the state the lobby's ignore list
gives (a `<muted>` player's id marked with bit 31), the connection up.

Nothing a match computes changes. A Blackout match's Tab view has the list
too (since 2026-11-09, so players can mute there): Ctrl with Tab held is the
cursor's as in any match. `check_tab_cursor_026g.py` runs both hooks from the
game's code beside the original.

## World check (patch 87, unreleased)

A game parses every world it is sent (0xE8) before its own reader takes it,
with the parse the match server runs on every upload: the crate
`../crates/world-frame` (`Frame::parse`, no_std, no alloc), a path
dependency of `rust/patches` and a member of srp-026g's workspace
(`../docs/notes/world_frame_check.md`). The frame must walk from the front
to exactly its end, no mask bit may be at or past the game's 20 slots, no
player state may be over the game's buffer for it, and the body may not be
over the 0xF000 bytes hash() serializes it into (patch 98, which also lets
the sections grow, so they have no cap of their own). Each of
these would kill the game in `game_state_history_item::deserialize`
(0x324D80) or `mutable_buffer::reallocate` (0x7AB70), and no world a game
made fails one.

The Rust `world_check` module has two lohooks:
- `world_load.unpacked` (0x27C0D0): before the load of an unpacked world
  (0x27C0D9), the world in the frame's mutable buffer at EBP-24h;
- `world_load.raw` (0x27C0FF): before the load of a raw world (0x27C111),
  the world the rest of the packet's reader (ESI).

A refused world is never loaded: the packet's reader is read to its end,
patch 97 requests a fresh generation for this recipient, a line goes to
`srp_patches.log` (every refusal: at most a line a second, each counting the
refusals since the one before), and the exit `refused` is the handler's epilogue
(0x27C1E0). Nothing a match computes changes. `check_world_check_026g.py`
runs both loads beside the original exe; `--drift` the client build against
the server build on kept worlds.

## The weapon kit (patch 68, unreleased)

A weapon holds up to six upgrades (two decals, camouflage, scope, and later
a muzzle device and a grip) in the client's three upgrade records
(`../docs/notes/weapon-kit.md`): srp sends the decals as records of their
own and one kit record in slot 3 that holds the first of scope,
camouflage, muzzle and grip and names the others by dict id. The encoding
is the crate `../crates/weapon-kit` (no_std, no alloc), which the servers
link and `rust/patches` builds in. The Rust `weapon_kit` module:
- `weapon_kit.query_room` (0x2F1771, a `code` hook, weapon_kit_026g.asm):
  translate_query's call of 0x2F2060, then A0h of room below its frame;
- `weapon_kit.query_records` (0x2F1776, a lohook): for a kit, the cook's
  records ([ebp+40h]) are the records (the kit's own valued 0) and one for
  each dict id it names, in that room;
- `weapon_kit.flash_upgrade` (0x2882E3): a kit's object gets `kit_own`,
  `kit_camo`, `kit_muzzle`, `kit_grip` (the AS3 interface's SetMember
  0x7C6A20), which the lobby movie's `UpgradeWindow.kitUpgrades` reads;
- `weapon_kit.attached_pair` (0x2885CE): the dict ids a kit names mark the
  inventory's items as attached to the weapon;
- patch 48's apply calls the entry `weapon_kit.preview_apply` (generated,
  the stack aligned to 16) through its dword +23h, which the build writes.

A malformed kit is refused: the item is built from its records as they
are. The lobby's weapon window has two decal slots. Nothing a match
computes changes (weapon-kit.md, "The simulation").
`check_weapon_kit_026g.py` runs the four sites and patch 48's apply beside
the original exe; selftest check 68 reads the sites.
## Music (patch 88, unreleased)

The main theme on the login screen, the lobby theme in the lobby, and the map's theme from its
loading screen to 15 s past the match-start announcement, each fading in and out over 2 s, never
two at once (the owner, 2026-10-28 and 2026-10-31; `../docs/notes/music.md`). Stock 0.26g plays no
music; the tracks are the content pack `music@1` and each mode's `ui.loading_music`
(`music-1.json`), as retail's. The Rust `music` module plays them in a sound scene of its own (the
bus, class 38) that the game never makes current: the sound thread's tick (`sound_world.tick`,
0x59AB1) keeps it among the active scenes and steps its volume, which the engine's own fade path
gives its submix with the general volume; the volume is the stock Settings' Music slider's
(`s_music_volume`, which the game's option names but never registered: patch 88 registers it at
`configs.start`, a saved cc_float of 0 to 100, and the main menu no longer greys the slider out)
times the fade. Its events: `game.tick` (the bus asked for, the 15 s,
a fade done), `login_menu.activated`, `lobby_menu.activated`, `level_loading.ui` (the mode's `ui`
table), `game_world_ui.welcome` (the announcement), `game.clear_resources` (the unload). Its tracks
are single sounds loaded by `query_resources` (class 256) with a callback of its own
(`resources.query_done`, a `callback` site: the generated entry handed to a boost function made
by 0x176D0, no site rewritten). The presentation only: no simulation change.
`check_music_026g.py` runs every hook from its site and the callback through the game's invoker,
and the slider's variable through the game's lookup and setter.

## The Game volume (patch 144, unreleased)

The stock Settings' Game slider lowers the game's own sounds (steps, shots, effects, interface
sounds) and leaves the music and the voice chat as they are (the owner, 2026-11-14;
`../docs/notes/game-volume.md`). Stock 0.26g's slider was dead: its option names `s_ingame_volume`,
which the game never registered (the option is its only reference). The Rust `game_volume` module
registers it at `configs.start` (a saved cc_float of 0 to 100, 100 at first) and copies it to the
sound thread every frame (`game.tick`); the main menu no longer greys the slider out. The engine
gives each sound scene's submix its fade volume x a factor of General (+2E8h); `sound_world.general`
(a lohook at 0x59ADF, exit 0x59B4B) replaces the sound tick's general pass: every tick each active
scene gets General x 0.01 x Game / 100, the music's bus (patch 88) General x 0.01 alone, and a
scene whose factor changed its submix's volume at once. At Game 100 it is the engine's pass. The
voice chat plays outside the engine (patch 66). Presentation only: no simulation change.
`check_game_volume_026g.py` runs the original's general pass and the build's on the same scenes,
the slider's cases, and the variable through the game's lookup and setter.

## Every run's logs in files of their own (patch 147, unreleased)

Every start of the game writes its logs to new files named by the run's start, so a player's folder
and a crash report carry the history of the recent runs (the owner, 2026-11-15;
`../docs/notes/run-logs.md`). The run starts at the process's first hook (`memory.allocate_arenas`,
before patch 83's at the same site): its stamp, the local time to the second (`2026-11-15_14-03-07`).
The engine's log, which logging_initialize named `Documents\Survarium\Survarium_<user>.log` and made
anew at every start (create_always), is `..\..\logs\Survarium_<user>.<stamp>.log` (in `game\logs`; its old logs an earlier exe left in Documents\Survarium deleted first) (`logging.log_named`, a
lohook at 0xE31F8 between generate_log_file_name and new_log_file); the client patches' log
(`vostok/log.rs`) is `srp_patches.<stamp>.log` in `game\logs` (beside the exe until 2026-11-17; the folder made when missing, CreateDirectoryA), made with CREATE_NEW and kept open, and
past 8 MiB the run goes on in `srp_patches.<stamp>_2.log` (no more `srp_patches.old.log`); patch
100's C `ad_log` writes through it (the entry `log.c_line`). A name of a stamp is never taken twice
(`_2` .. `_99`, past the stamp's highest); before a file is made its kind's least recently written
files are deleted past 100 files or 500 MiB, never the running run's, past one Windows refuses
(`vostok/run_log.rs`); the engine log's folder ends where the ANSI code page says (IsDBCSLeadByte,
a Shift-JIS trail byte 5Ch is no separator). The old unstamped files are left as they are. Lines
logged before the run's start (none in the game; the Unicorn checks, which run hooks alone) still
go to `srp_patches.log`. Presentation only: no simulation change. `check_run_logs_026g.py` runs the
engine's site and ad_log on a made-up disk.

## A bullet stops a drug (patch 84, unreleased)

A bullet that hits a player stops the healing drug he is using (the owner,
2026-10-31; `../docs/notes/drug-interrupt.md`): in its use time it never
starts healing, in its active time it stops, what it healed stays; the unit
stays used. The Rust `drug_interrupt` hook is in `base_player::hit_impl` once
`damage_model::hit_body_part` said the hit took health (0x2D9CB1): for a hit
of type `ranged`, each of the victim's inventory slots holding a drug in use
that heals (influences, so not the painkiller) gets the game's own
`medkit::set_active(0)` (0x33D390, `engine_medkit_set_active`), the end
medkit::tick gives a spent drug. A match's computation changes: every client
of a match needs it. `check_drug_interrupt_026g.py` runs the hook from the
game's site in the patched exe, and the game's own set_active(0) in the use
time, the active time and between them.
The stopped drug's quick slot shows red for a second of game time (display
only, through patch 77's hook and the hud's QuickSlots; `check_consumable_activity_026g.py`,
`../scripts/consumable-activity/check.sh`).
## Gun-stock hits kill (patch 108)

A melee hit kills, wherever it lands (the owner, 2026-11-05; `../docs/notes/hand-kill.md`;
revision 50 had it for the hands only). The Rust `hand_kill` hook is in
`damage_model::hit_body_part` once invulnerability is applied (0x2E50C7, patch 94's
`medical.hit`, ours first): a blunt hit on any zone with an attacker (another player; a
fall's attacker is the victim) deals 1000 from there, so its share of pain (5 % at the
least, an arm's or a hip's) empties it, the game's own pain death (the kill feed's pain
mark). A match's computation changes: every client of a match needs it.
`check_hand_kill_026g.py` runs the chain from the game's site in the patched exe.
## Map ids over a byte (patch 154, unreleased)

A maps_dict id over 255 loads that map (the owner, 2026-11-16; client_patch.md §3.86). The match
options carry the map as one byte (+577B4h, match_options::deserialize 0x1F0EAD); its six readers
(0x234CFD, 0x27AFA7, 0x27BC26, 0x27BE8B, 0x2A3603, 0x2D01F3, each `movzx r32, byte [r+577B4h]`)
read the dword +577B8h instead (`mov r32, [r+577B8h]` and a nop; `MAP_ID_READERS`), the game's
"match maker id", only logged. `map_id.rs` fills it at both options reads (static info and a
replay's chunk 1, first in their chains): srp's block's tag 4 (a u16 over 255, its low byte the
options' byte), else the byte. Without the tag every reader gets the byte as before. Nothing a
match computes.

## Two keys save a screenshot (patch 152, unreleased)

F11 saves the picture on the screen and F12 the same frame without the interface, as PNG files
in the game's folder `screenshots` (the owner, 2026-11-16; `../docs/notes/screenshots.md`). The
game has no screenshot key of its own.

**The keys.** The action table's two spare entries: `torch` (1Ah, 0xA74CBC) and `night_vision`
(1Bh, 0xA74CD0), kinds 5 and no default key, which nothing reads (the game world's switch is
11h..19h, 0x25CE1C; the player's input table 0xA746E0 has neither; 0.10b's source names them only
in the table). Their rows in patch 149's moved action table (`item_hotkeys_026g.asm`) name them `screenshot` and
`screenshot_no_ui` with the default keys F11 and F12, and patch 62's `controls` gets their rows,
the 44th and 45th (`st_screenshot_action`, `st_screenshot_no_ui_action`). F11 was patch 62's:
its entry (19h, 0xA74CA8) is named `hide_interface` with the default key F9. The new name is what
moves the key for a player who has a saved `user.cfg`: the binder binds each entry's default at
its construction (set_default_controls 0x2078A0), then `user.cfg`'s lines run, and a bind takes
its key from every other action of its kinds (bind_key 0x207DC0); the old line
`bind toggle_replay_ui kF11` would take F11 back from `screenshot`. Under the new name that line
names no action: action_name_to_ptr (0x207AD0) logs it and gives 0, bind_key returns, and the
three defaults stand (`check_hide_ui_026g.py` runs that line through the game's bind_key). The
lobby's replay texts, which named F11 for the replay's controls, say F9.

**The press.** `keyboard.events` (keyboard::execute after GetDeviceData, 0x3B914B; after patch
110's moved keys): each event that went down (its dwData bit 80h) is asked of the game's binder
for kind 1 (the engine world's game, its binder +5344h), whatever screen is up; `screenshot` or
`screenshot_no_ui` asks for a picture. The key is not taken.

**The picture.** The frame's draw (0x13D010) writes the scene to the swap chain's back buffer,
calls renderer::render_flash_ui (0x13CED0, at 0x13DB3D), which draws the interface's movies over
it (flash_renderer::present 0x2AF0F0), draws the engine's own lines and presents
(res_render_output::present 0x3CF7F0 at 0x13DD46). A picture without the interface is taken at
render_flash_ui's start (`render.flash_ui`; the output window its second argument, the render
output its +30ACh), one with it right before the swap chain's Present (`render_output.present`,
after patches 83's and 125's handlers). There (`vostok/back_buffer.rs`) the swap chain's buffer 0
(IDXGISwapChain::GetBuffer; the swap chain the render output's +0CCh) is copied to a staging
texture of its size (its device's CreateTexture2D, the immediate context's CopyResource) and
mapped for reading, which waits for the GPU; formats of four bytes a pixel and one sample are
read (R8G8B8A8, the game's, and B8G8R8A8), any other is refused with a log line.
`engine_026g.py` takes a COM row for IUnknown::Release (slot 8) for the two references.

**The file.** `..\..\..\screenshots\<date>_<time>.png` from the working folder
(`game\binaries\x86`), the folder made at each picture; a second's further pictures `_2` to `_9`;
a name is taken only when no file has it. The PNG is the patch's own (`screenshot/png.rs`, safe
Rust, no allocation: 57 KiB of the arena's state for one filtered row and one chunk): 24-bit, each
row Paeth-filtered, one zlib stream with one dynamic Huffman code made from every 16th row, runs
of a byte or of a pixel as its only matches, IDAT chunks of 32 KiB. Written on the thread that
draws: the frame waits for the file. Each picture is a line of the patches' log (its name, size
and time, or why none was taken). Presentation only: no simulation change.

## A gun-stock hit disarms a trap (patch 151, unreleased)

A melee hit on an armed trap defuses it as a bullet does (the owner, 2026-11-15;
`../docs/notes/trap-stock-hit.md`). `booby_trap_core::hit` (0x305540, the slot
`bullet::try_pierce` calls on what its ray met) goes on only for a hit of the trap set's
`defuse_by_hit` type, ranged; the melee bullet is blunt. The Rust `trap_stock_hit` hook at the
hit's entry (`trap.hit`) sends a blunt hit to where the trap's own type goes on (0x305552: the
game's defuse); every other hit runs the game's test. A match's computation changes: every
client of a match needs it. `check_trap_stock_hit_026g.py` runs the hit from its entry in the
original and the patched exe.
## Dropped-weapon pickup (patch 85)

A player takes the gun a dead player dropped: Use on the gun lying on the
body, within 2.2 m. The spec and the evidence: `docs/notes/weapon_pickup.md`.
`rust/patches/src/weapon_pickup.rs` (the records, the decisions, the log)
over `vostok/pickup.rs` (the native moves) and `vostok/gun_cook.rs` (the
cooked gun); the shared rules (`crates/weapon-pickup`) are the server's too.

**The copy.** At a death that drops a gun (the held client weapon in slot 7
or 10), on every client at the same tick, that gun alone is cooked: one
query of the player cook's own inventory request (41h) from a copy of the
player's profile keeping that weapon slot and the ammunition slots, its
completion a boost member callback (0x27D280). A replayed death finds it; a
copy is never freed mid-match once it was registered or in hands (the
engine keeps raw pointers to a weapon, e.g. a bullet's +0Ch/+40h): it lives
until its last holder is destroyed, and an idle one is its donor's next
drop's gun with the same kit and slot. An untaken copy is freed at the frame
after its body left the world (base_player::remove(1)). 192 tickets: 120
recipes at most plus 60 in use. A pickup whose gun is not in yet waits on
dispatch_callbacks (0xE5AB0), at most 2 s.

**The record** (`weapon_pickup::Record`, 48 bytes, version 4) after each
player state's two kit indices (`pickup.save` 0x2DAF70, `pickup.load`
0x2DB4CF): its drop (open with kit and slot, or taken), the gun picked into
each weapon slot (tick and recipe), the pickup waiting for its switch (slot,
pick, the donor's magazine) and, for the server, what each pick parks of
the own kit (the own gun's magazine, up to four own stacks: slot and
rounds). The server reads the native fields from `FIELDS_AT` and counts a
borrower's own ammunition from the parked part (borrowed ammunition is
never charged).

**The pickup** (artefact_carry's `carry.filter` calls `on_filter` with the
raw actions first): the command (patch 78's bit 29 with two or more quick
bits) is decided by `weapon_pickup::decide` (any gun for the gun in hands,
as the carry rules after modifiers 64 and 25 allow); every check of the
install is made, the drop taken, the gun registered under a reserved
registry id of its own (core+18B4Ch ids 195..254, three a place) as the
pending object, and m_need_to_select_animations (+33Eh) set as a weapon
key's changed input does: the game's own switch (tick_active_object 0x2D7650)
holsters the gun in hands on that tick. Fire and reload are cleared from
the applied actions until the swap (E interrupts the firing; the gun ends
its shot). Weapon keys meanwhile are ignored (`pickup.tick_active`);
only the picker's death cancels; past 3 s the game is asked each tick to
look at the switch, never forced. At the switch (`pickup.switch`
0x2D76D0) the gun in hands is put away as the native switch does
(deactivate(1), forget_active_object, in its slot), then the slots are
swapped (set_item 0x2FC620), the gun's ammunition moved into the own gun's
slots (the own stacks parked in the copy's inventory) and rebound, the gun
bound to the core under the slot's reserved id, and set_user, initialize,
the donor's magazine, activate(1). base_player::remove(1) and a loaded
record put back what the record does not name (the held pick put away
first); a re-installed copy that was in hands here gets no weapon call of
ours (the reader set_users and activates it). The crate's checks and use
(`pickup.can_use`, `pickup.use_hint`, `pickup.resupply`,
`pickup.client_resupply`) see the own kit and refill the borrowed gun's
loaded stack by the game's bags rule, for free.

**The bullets.** A bullet record names its weapon by the shooter's slot and
the ammo's ordinal; after a swap the slot holds another gun. Its quiet byte
(+80h) is always written and read (`bullet.save_quiet` 0x32C148,
`bullet.load_quiet` 0x32BE12), and an ordinal past the loading gun's ammo is
its none (`bullet.load_ordinal` 0x32BDBA).

**The local client** (nothing a match computes). At `carry.weapon`
(0x2477C8) the gun of an open drop is kept by place (its transform and the
copy's model box); a taken drop's gun and a picked gun on a dead holder are
taken out of the scene. At `player_icons.update_start` (artefact_carry's
on_hud) the eye's 2.2 m segment into a kept box padded by 15 cm, patch 78's
ray clear, gives `show_artefact_offer("st_weapon_pick_up", name)`; a gun
aimed at that cannot be taken says why (`st_weapon_cannot_carry`,
`st_weapon_one_gun_only`, `st_weapon_no_gun_in_hands`,
`st_weapon_switching`, `st_weapon_already_taken`,
`st_weapon_cannot_pick_up`). At `input_builder.end` Use's press on it is
sent as the command (`weapon_pickup::encode`, `sane`), and stays the
pickup's until Use is let go.

Every decision and every copy's address at each step are logged to
`srp_patches.log`. `check_weapon_pickup_026g.py` runs the hooks on the
game's own code (set_item, remove_item, set_owner, tick_active_object, the
bullet record's branch sites). A row of `simulation_changes.tsv`.

## A weapon shown while aimed keeps its body (patch 91, unreleased)

After a resync the held rifle could be drawn as its sight and the hands alone (the owner's
screenshot, 2026-11-01; `../docs/notes/weapon-show.md`). weapon::on_show (0x243DD0) took an
aimed branch when the weapon's scope view (+181Eh, the world's: a resync gives it from the
snapshot) was on in first person: the aimed sight in, +181Dh (the aimed sight in the scene) set,
and so no body (the body's add at 0x243EFD waits for +181Dh 0). With a red dot (an optic whose
`hide_weapon_on_aim`, +11Ch, is false: every EOTech, Aimpoint, Cobra, Docter and DeltaPoint)
nothing added it back when the aim was released.

**The patch** (`WEAPON_SHOW`, every full build): 0x243E32 `jz near 0x243EC7` (`0F 84 8F 00 00
00`) becomes `jmp 0x243EC7` / nop (`E9 90 00 00 00 90`): on_show always adds the idle sight and
the body, as 0.10b's did, and the next weapon::draw (0x244F80) aims through the game's own
add_aimed_rifle_scope_to_scene (0x244B60), which takes the body out (and hides the hands) for a
full-screen scope alone. Six bytes; no relocation under them, nothing aims inside them.

Drawing only: +181Eh is never written; no row in
`../crates/session/src/v026g/simulation_changes.tsv`; games with and without it play together.
`../docs/notes/client_patch.md` section 3.60 has the proof, and why the body's test stays on
+181Dh rather than on the body's own in-scene byte.

Checked: `selftest_026g.py` check 91; `check_weapon_show_026g.py` runs on_show and the draw's
models with the game's code for the scope (the renderer stubbed with its in-scene byte): the
original loses the body in first person with a red dot, the build keeps it, every other case
ends each draw as the original. **Not run in a game.**

## A weapon hidden while aimed leaves nothing in the scene (patch 309, unreleased)

The owner, 2026-12-06 (revision 86): "sometimes after a match your weapon from previous match is
floating in the air", "and actually always on top through all walls".

**What it is.** The body model of the gun the player held when the last match ended. The match
world's render scene is made once a run (game_world::load asks for it only while the world has
none, 0x1F8D5E) and a match's unload takes no model out of it (its last call only empties the
texture streaming's lists, 0x1F8C8E), so a model nobody removed is drawn in every later match of
that run, at the place it had. A first-person gun's models carry the foreground byte (instance
+114h, weapon::set_foreground 0x243D40), which draws them in the first-person pass, after the
world and over it: through every wall.

**Why it stays.** weapon::on_hide (0x243FA0) takes a weapon's models out by the weapon's aimed
byte (+181Dh: add_aimed_rifle_scope_to_scene put the aimed sight in), and two of its cases are
wrong (0.10b's on_hide had neither):

| hidden while aimed | on_hide does | left in the scene |
|---|---|---|
| a red dot (`hide_weapon_on_aim` 0), first person | skips the body for any optic (0x243FE7), takes the aimed sight out | the body |
| a full-screen scope (`hide_weapon_on_aim` 1), first person | the body is already out; takes the aimed sight out, shows the hands | nothing |
| any optic, out of first person | skips the body, asks the idle sight out, which is not in (0x2440C9: the renderer's assert) | the aimed sight, and the body under a red dot |

A weapon is hidden so when its player is taken out of the world while the aim is drawn. A
match's end does it: on_finish_match's game_world::unload first clears the world core, which takes
every player out (0x2D0802: player::remove(1), base_player::remove, weapon::deactivate(1),
on_hide(1)), before the network client lets its local player go, so the player's own weapon is
hidden in first person. So does a match whose connection is lost. A match that ends while the
player aims through a red dot leaves the gun's body; the weapon is freed after it, the scene
keeps the model.

**The patch** (the Rust patch `weapon_hide`): at on_hide's entry (`carry.weapon_hide`, order 1,
after patch 78 gave back the models it held), when was_visible is set, the weapon has an optic,
+181Dh is set and the case is one of the two wrong ones, the weapon is first put back to idle by
the game's own remove_aimed_rifle_scope_from_scene (0x244C50, what weapon::draw calls when the
aim is released: the idle sight in, the aimed one out, for `hide_weapon_on_aim` the body back and
the hands shown, +181Dh 0); on_hide then hides an idle weapon, which it does right. In first
person the scope view (+181Eh) is cleared as on_hide's own aimed branch cleared it (0x2440B9);
out of first person it is left, as the original leaves it. One line in `srp_patches.log`
(`weapon_hide: a weapon hidden while aimed: put back to idle first (...)`).

weapon_cook::delete_resource (`attachments.release`, order 0) also says a weapon freed with one
of its own models still in the scene (`weapon_hide: a weapon freed with its body still in the
scene`): none should be; a line is another way in.

Drawing only: nothing a match computes, no row in
`../crates/session/src/v026g/simulation_changes.tsv`.

**Checked:** `check_weapon_hide_026g.py` (`tools/check weapon-hide`, Unicorn): on_hide whole in
both exes on made-up weapons (no optic, a red dot, a full-screen scope; idle and aimed; in first
person and once the network client let its player go; was_visible 1 and 0): the original leaves
what the table says, the build nothing, the hands shown again, +181Eh the original's, no model
added or removed twice; every other hide is the original's call for call.

**Played** (2026-12-06, a headless local game: one account, an H&K MP7 with an EOTech 552, Team
Deathmatch on Rudnya in a private room, the same spawn each match):

| | a match ended while aiming | the next match of that run |
|---|---|---|
| a build with the two lines and no fix | `a weapon hidden while aimed` (its body would be left), then `a weapon freed with its body still in the scene`: when the match's 15 minutes ran out (once), and when its connection was lost (three times) | the gun's body hangs where the player aimed from, drawn over the walls |
| the build | `a weapon hidden while aimed: put back to idle first`; no `freed with` line: when the connection was lost (once) | nothing hangs there |

A death by the suicide key and its respawn, a pocket item used and a switch to the second weapon,
each while aiming, hide no weapon with its aim drawn (no line). Not played: the build at a match
whose time runs out (the same call as a lost connection's, from on_finish_match's other caller),
a carried artefact (patch 78's handler runs first on the same site), a resync while aiming, a
full-screen scope, a match with other players.

## What a match's rules put in its project leaves it with the match (patch 311, unreleased)

A crash of 2026-12-06 (revision 87, Freeze Tag): the match server let a game go that had not installed
a late joiner's place in 15 s; the game came back to the same match 3.4 s later and crashed in the
load (read of 4 at 0x2F4768, in respawn_point_core's insert 0x2F4760).

**Why.** When a match is ready, its rules add objects to the project's server objects
(add_server_object 0x22B610): the respawn rule each of its points (0x317040), the gather and vi_spawn
rules of the battery modes each victory-items container (0x313EA0). on_inserted (0x2F8720) then
inserts every server object. Nothing takes them out again: they die with the rules at the match's end
(a point's zones freed and cleared by 0x2F4500, a container released by 0x2668A0) and the project
keeps the entries. A project still referenced when the next match on its map asks for it is that
match's project: it then holds the old match's dead objects before the new ones, and on_inserted
reads a dead point's null zones or calls a freed container. The crash dump's project held each of
the map's 20 points twice.

**The patch** (the Rust patch `match_objects`): at pvp_match_core's project step's entry
(`match_core.insert`, 0x2D5860) the match, its project and the project's count of server objects are
kept; at that match's unload's entry (`match_core.unload`, 0x2D57F0, game_world::unload's first step,
the match holding its project) the server objects are cut back to that count: whatever its rules
added goes, the project's own objects (its cook's, added before any match) stay in order. No log
line; nothing a match computes, no row in `../crates/session/src/v026g/simulation_changes.tsv`.

**Checked:** `check_match_objects_026g.py` (`tools/check match-objects`, Unicorn): a rejoin onto one
project, the rules' own steps run through their vtables: a respawn rule of either class, a gather or
vi_spawn rule of either class beside one, a gather rule alone: the original's on_inserted faults at
0x2F4768 (a dead point) or 0x2F8756 (a freed container), the build's inserts the project's own objects
and the new match's objects once each, the own objects kept in order with their configs; an unload of
a match never made ready or of another match, and a match without a project, change nothing; both
sites return with the original's stack and registers.

## Shots stay audible under heavy fire (patch 96, unreleased)

The owner (2026-11-05): with a lot of shooting the sound breaks up and the bullets' sound
disappears. The engine's limits, all fixed: the game world's sound scene has 512 sound instances
and 196 propagators (game_world::load 0x1F8DB6, 0x1F8DBD), the world 64 voices (sound_world +68h);
a shot is one instance and one propagator a layer of its composite, and a propagator lives its
layer's length plus its way to the listener. The ported guns' shot composites carry a 9.2 to 9.9 s
tail at every distance (`environments/level_01/automatic/outdoor/rudnya_outdoor*`: Vepr-12,
Saiga-12, Jackhammer, PKP, Glock and the other 0.29/0.69 ports), the AK family a 4.2 s forest
echo. Under automatic fire the tails take every propagator and every voice: create_sound_propagator
(0x5D2A0) returns 0 and the new sound is never heard; create_sound_voice (0x59E70) returns 0 and
the sound waits in silence, the voices given first come first served and taken back only from a
sound under the gain floor (the HDR cull, 0x5CAD4). So the next shots, impacts and steps go
silent until the tails end (the tails a fresh shot hears at an offset when a voice comes free).

**The patch:**

- `SOUND_POOLS`: 1024 sound instances and 1024 propagators (224 KiB of the scene's unmanaged
  allocation instead of 89 KiB).
- The Rust patch `sound_voices`, a lohook at `sound_scene.voice_made` (0x5CAB0, after
  calculate_hdr_audio_frame's call of create_sound_voice; the sound thread): a propagator refused a
  voice takes the voice of the quietest voiced and displaceable propagator of the scene (its sound's
  options' can_be_displaced, +11h, asked of the emitter's slot 2 as the HDR cull asks it,
  0x5CAC3..0x5CACD; true by default, 0x6129F) when that one's loudness
  (its gain by distance, its master's when it has one, times its sample's amplitude now) is under
  half its own. The voice is let go as the HDR cull lets one go (detach_voice 0x5CB80, +48h 2000
  ms) and the world asked again. Tails late in their decay give their voices to new shots; two
  sounds of about one loudness never take a voice back and forth; a quiet sound never takes a loud
  one's; a sound whose raw_options say `can_be_displaced` false never loses its voice (in the
  shipped content: the walk and crouch steps of most materials, the metal, mud, rubber and
  squeaky-wood impacts, and many first-person shot layers, the AK family's 4.2 s forest echo among
  them; the ported guns' first-person tails have no options of their own and are displaceable).

- The bound (`sound_voices_026g.asm`, three `code` hooks): voice_factory::new_voice (0x5E5C0)
  walks its mono or stereo source voices round-robin until one has no owner and never stops
  when all are owned (the count at 0x5E602 is never compared), so the sound thread would spin and
  no sound play again (0.27d0, 0.28a2, 0.31a2 alike; retail 0.46c2's 0x8D1370 walks one pass and
  returns 0). Now one pass, 0 back; sound_voice's constructor (0x631D9) stores the 0 and returns
  without writing through it; create_sound_voice (0x59F8E) lets such a voice go (its sound's
  release as ~sound_voice does it from 0x5A47B, the wrapper back to the pool) and answers 0, as for
  a full pool. With 64 sound voices and 64 source voices of each kind it is not reached today (a
  sound voice owns one source voice at most, its release clears the owner, 0x5A474), the voice
  hand-on included: it is the guard against a leaked owner or a later change of the counts.

Not taken from retail, and why:
- **Retail's loudness sort** (0.46c2 sorts the propagators before the grant loop, 0x8CEC21): in
  0.26g a propagator's grant loudness is its distance gain alone (+4Ch), so a shot's 10 s tail is
  as loud as the next shot of the same gun and a sort cannot put the shot first; and it hands out
  free voices only, while the tails hold all 64. The hand-on uses gain x the sample's amplitude
  now, which tells a fading tail from a new shot.
- **128 + 128 voices** (0.46c2's `snd_max_mono_voices`/`snd_max_stereo_voices`): three numbers
  (the 64 sound voices at +68h and both source pools, 0x58E79) and 192 more XAudio2 voices at all
  times for what the hand-on already gives; a PKP's tails alone (~100) would still fill 128.
- **Guards of the null orders** (free_object 0x5B44A, play 0x5AC9E, OnBufferEnd 0x5DE94 write
  through a failed allocation): those allocations are the world user's order allocator and the
  multi-threaded allocator (0x5DF10: 0 only when malloc 0x106EF0 fails or at shutdown, flag
  0x1F1D61B), one per order or buffer end; neither the bigger pools (allocated once with the scene,
  its unmanaged resource) nor the hand-on (no order) asks for more of them. Out of memory there is
  the game's end anyway.

Nothing a match computes (sounds only). Checked: `check_sound_voices_026g.py` (nine scenes, the
original never takes a voice; a sound not displaceable keeps its voice; new_voice with a free voice and with all owned, the original never
returning; create_sound_voice whole on a made-up world, with a source voice and without), the
self-test's `test_sound_pools`, `cargo test` and clippy of `rust/`. **Not run in a game.**

## The render thread never reaches a Scaleform queue being destroyed (patch 93, unreleased)

Two players' crash reports of revision 40, the same stack, at the switch from a match to the
lobby: the render thread's `flash_renderer::present` (0x2AF0F0) -> `RTHandle::NextCapture`
(0x50FEC0) -> `DrawableImageContext::OnNextCapture` (0x572660) -> `DICommandQueue::OnNextCapture`
(0x5EE080) -> `updateCPUModifiedImagesRT` (0x5ED340), whose EnterCriticalSection of the queue's
lock (+44h) wrote to 0x14: the queue was freed. A stock Scaleform race (0.21d's bodies are the
same): a DrawableImageContext keeps a list of its command queues guarded by its lock (+24h), which
Add/RemoveCaptureNotify (0x5726B0, 0x5726F0) take, but OnNextCapture walks the list without it,
and a queue whose last reference goes on the main thread is destroyed (its destructor 0x5ED1E0
removes it, then frees it) while the walk is at it or about to go to it.

**The patch** (the Rust patch `scaleform_capture`, two lohooks, `sites_026g.tsv`):

- `scaleform.di_next_capture` (0x572675, after OnNextCapture's own ExecuteNextCapture, its
  vtable+4): our walk instead of the stock loop, then its epilogue (0x57269C). Each queue of the
  list whose count is not 0 gets `DICommandQueue::OnNextCapture` with the capture's notify, in the
  list's order, with a reference of ours held across the call; the context's lock is held only to
  read the list and take that reference (a compare-exchange from a count not 0), and the reference
  is let go after the lock is left (`vostok/drawable_image.rs`).
- `scaleform.di_queue_destroy` (0x5ED1E0, the destructor's start): the queue leaves its context's
  list (RemoveCaptureNotify) while its count is still 0; the stock body then writes the count 2
  and removes it again, which finds it gone. So a queue in the list has its true count, and one at
  0 is being destroyed: the walk passes it over.

The lock is not held around the walk's calls (the shape that only locks the stock loop): the main
thread takes it with a queue's own lock held (mergeQueueWith 0x5731F0 releases the other image's
queue with its own queue's lock held, and a last release runs the destructor, which takes the
context's lock), while the walk's call takes each queue's lock: that order would deadlock. Here the
context's lock stays a leaf, as in the stock code. Drawing only: no row in
`../crates/session/src/v026g/simulation_changes.tsv`. `../docs/notes/client_patch.md` section 3.61
has the evidence.

Checked: `check_scaleform_capture_026g.py` runs OnNextCapture from its start and the destructor
past its own removal, the game's Release and RemoveCaptureNotify, on made-up contexts of three,
none, a dying queue, a queue destroyed while the walk is at the one before (the original reaches
the freed queue), and the walk's own reference the last; the lock never held across a call, every
list read made with it, the references and registers as they were. **Not run in a game.**

### 95. A missing animation id is logged (a diagnostic; the next release's revision)

The rev47 crashes at 0x1F18C8 (drawing a player's held weapon) read the animations registry's
ids' vector at 0FFFFh: the registry's lookup (0x2D6590) had no entry for a clip pair, and its
0FFFFh went into the player's animation tree. Which clip, and why nobody registered it, the
dumps cannot say (no heap). `../docs/notes/animation-ids.md` has what is known: the registry,
who registers (`player::register_animations` 0x2D8100 and the match rules, at the world's load,
and a late join's install), the full dump's 221 entries, the owner's crash and the pickup just before it.

**The patch** (the Rust patch `animation_id_log`, one lohook, `sites_026g.tsv`
`animations.id_missing`, 0x2D65EE: the lookup's 0FFFFh exit, its `pop edi / pop esi / mov
eax,0FFFFh` replayed): each distinct missing pair, at most eight a run, is written to
srp_patches.log: the clips' addresses and names (the resource's name registry entry, +B0h, its
name +8), the registry's id count, the resolver's return address and the six stack words above
its arguments. The lookup still returns 0FFFFh: nothing a match computes changes, no row in
`../crates/session/src/v026g/simulation_changes.tsv`.

Checked: `check_animation_id_log_026g.py` runs the lookup from its entry on a made-up registry
in both exes: a registered pair (its id, no line), a missing one (0FFFFh, the registers kept, the
lines), the same again (no line), a pair of two resources, a resource without a name, a ninth
pair (no line). **Not run in a game.**

## A world takes no input whose rotation no client makes (patch 99, unreleased)

0.26i fixed "crashes of all clients in the game associated with sending 'bad' input of one of the
clients": from 0.27d, `game_world_core::change_input<player_input>` refuses an input whose
rotation (two half floats) is a NaN or an infinity before it touches the world ("change input
(client %s) request REJECTED, reason: input is invalid", event action 6). 0.26g's (0x1FAB50) takes
any, and every world then adds it to that player's angles for good. The match server already
refuses such inputs (`PlayerInput::rotation_is_sane`); this is the client's twin.

**The patch** (the Rust patch `input_check`, one lohook, `sites_026g.tsv`): `change_input.player`
(0x1FAB50, the function's start; every input a world takes comes through it: local, relayed,
moved, a replay's). An input whose two halves are each a number under 1024 radians goes on; any
other is refused as 0.27d refuses it: EAX 6, the exit `refused` (0x1FAC4E, its `ret 24h`), nothing
of the world written, a line to `srp_patches.log`. A refused local input is never sent. The bound
is the server's (a superset of 0.27d's): the server never relays an input it refuses, so no
relayed or replayed input is refused here that the server took.

Every world refuses the same inputs, so they stay the same, but a world given one now plays on
without it: a row `next` in `../crates/session/src/v026g/simulation_changes.tsv`.
`../docs/notes/client_patch.md` section 3.62 has the evidence.

Checked: `check_input_check_026g.py` runs change_input's start on rotations a mouse makes (the
build at 0x1FAB56 as the original, every register the same) and on NaNs, infinities, 65504 and
±1024 as either half (the original keeps them; the build returns 6 with its arguments popped, the
callee-saved registers kept, nothing written, the line logged). **Not run in a game.**

## A side mouse button is no left click in the menus (patch 102, unreleased)

The mouse gives every listener the key 151h + its button. The five handlers that pass a mouse key
to their Flash movie (the lobby, the login screen, the options, the match's menus and the swf
input translator) turn 151h/152h/153h into the movie's left/right/middle and every other key into
the left button: the side buttons clicked whatever was under the cursor (0.60's "pressing
additional mouse buttons in the lobby counted as pressing LMB"). `MOUSE_BUTTONS` retargets each
mapping's `jne` past 153h to the handler's own return after the movie's call (five 2-byte writes):
the key is taken, the movie gets nothing. Nothing a match computes. Addresses: `client_patch.md`
3.63; checked with `check_mouse_buttons_026g.py`; not run in a game.

## A step first made by a re-simulation is heard (patch 101, unreleased)

The players' "footsteps randomly drop out" (B20). `on_player_sound_event` (0x2A6470) plays a
step only when its time is past the newest tick simulated once (`maximum_time`, core +18FC4h,
compared at 0x2A6488). A game re-simulates another player's ticks when his input comes late, and
a step that only the re-simulation has (he started, stopped or changed pace) falls at a played time
and is never heard. 0.27d0 dropped the test (its effect plays each foot's newest step time at the
next frame).

**The patch** (the Rust patch `footsteps`, one lohook, `player_sound.step_guard` at 0x2A6485):
a step past the played time plays as before; a re-simulated one plays when it is less than 250 ms
before the played time and the same foot of the same player object played nothing in the 250 ms
before it (a copy of a played step, moved by the correction, stays single; a long re-simulated
window plays each foot's newest step at most). Rustles and the other tests are the game's. Nothing a match computes.
The rules and the 0.27d0 code: `../docs/notes/footsteps.md`; the addresses: `client_patch.md` 3.64.
Checked with `check_footsteps_026g.py`; not run in a game.

## A step on a walker-only floor sounds (patch 153, unreleased)

The owner: "even right now when walking on rails, sometimes no sound is heard at all"
(`../docs/notes/footsteps.md`, "Silent ground"). `step_manager::on_step` (0x248AD0) casts one ray
from 1 m above the foot, 2 m down, that meets only the collision bullets hit, and a step whose ray
meets nothing is silent: on a walker-only floor (cgroup 2) more than 1 m over its hittable
surface. 0.69d steps on the material its character controller stands on when the ray misses.

**The patch** (the Rust patch `step_ground`, one lohook, `step.ground` at 0x248B5A, after the
ray): a hit goes on as the game's. A miss steps as 0.69d: on what the player's character
controller touched at its last step-down sweep (four read-only hooks in its callback 0x84420 and
the sweep 0x84FE0: `step_down.first`, `.second`, `.result`, `.cached`; footsteps.md, "The
contact"), a face without a material taking the named hittable surface near the touch (from 10 cm
over it to 30 cm under it, under it and then on rings to 30 cm across: its model's own metal),
else `default`; nothing touched (in the air): silent as before. A found ground goes on at
0x248B77 (EAX the material), the sound at the foot. `vostok::step::play` plays a step of a ground at a point for a player through `on_step` (for
the ladders), and `footsteps::decide` is patch 101's rule for such steps. `SKHID_STEP_LOG=on`
writes a line a step to the patch log (its body: the root, the foot's offset, the controller's
support normal, velocity and on_ground) and one a step event at patch 101's guard (off: one cell
read). Presentation only, nothing a match computes. The empty foot pairs are data: the edit list
`step-sounds-1.json`. Checked with `check_step_ground_026g.py` and `check_footsteps_026g.py`;
played by the owner on 2026-11-16 (a diagnostic build: the Chemical Plant, 53 of 153 steps silent
before the contact, 5 of 127 after, all in the air).

**Wading** (the owner, 2026-11-16, of Rudnya's pond: "I want them there";
`../docs/notes/footsteps.md`, "Wading"). Every step first looks at the map's drawn water (the
pack `water-steps`: each project's water surfaces as collision of cgroup and cmask 1000h, which
nothing else of the game meets; the edit list `water-steps-1.json`), with the same `ray_test` and
reach: water at least 0.2 m deep over what `on_step`'s ray met (or over the foot, when it met
nothing) is the step's ground, deep_water at the surface over the foot. Shallower water, water
under a plank and a stock water plane `on_step` meets itself are the game's step. Presentation
only.

## The sound follows the audio output device (patch 100, unreleased)

Players' report (B43): when the audio output device goes or changes (a headset unplugged, a
Bluetooth headset connecting, the default device switched), the game has no sound until it
restarts. 0.26g makes its XAudio2 2.7 engine and mastering voice once, on the default device of
that moment (`sound_world::initialize_xaudio` 0x59080), registers no engine callback and watches
no device; after XAudio2's critical error (its device gone) the engine is stopped for good, and a
new default device is never used. XAudio2's only way back is a new engine, and a mastering voice
goes only after every other voice, so 0.69 (`stop_mastering_voice` / `restart_mastering_voice`)
makes every voice again; this patch does the same for 0.26g.

**The patch** (`audio_device_026g.c`, `audio_device_engine_026g.c`; the arena's blocks
`audio_device.code` and `.state`; `AUDIO_DEVICE_HOOKS`):

- initialize_xaudio's two XAudio2Create calls (`call 0x5A640`, 0x59187 and 0x591C8):
  `audio_device_create` makes the engine and gives the game our proxy of it; each voice made
  through it is a proxy of ours that forwards every call and keeps what it set (sends, effect
  chain and parameters, volumes, matrices, filters; a source's format, callback, frequency ratio,
  started state and the buffers whose OnBufferEnd has not come). An engine callback of ours
  (OnCriticalError) and an IMMNotificationClient (OnDefaultDeviceChanged, render, not
  communications) raise event bits.
- sound_world::tick's process_orders (`call 0x59DD0`, 0x59AAC, the sound thread):
  `audio_device_orders`, then process_orders. After an event (a default change only when the
  default device's id is another), a rebuild: a new engine and a mastering voice on the device the
  game's rule picks first (on failure nothing changes, tried again 2 s later, quietly); then the
  old voices, master and engine go, and every voice is made again from what was kept, the pending
  buffers queued again in order (a flushed one, which the game makes at every detach_voice and a
  dead or stopped engine never ends, is ended by the rebuild itself and never played again), the
  game's pointers unchanged.
- A stopped voice is flushed only after the processing pass running ends (the engine callback
  counts the passes). Wine's XAudio2 (FAudio 26.02, Wine 11.8) lets the voice's locks go around
  each voice callback while it decodes. detach_voice's Stop and FlushSourceBuffers, run during
  that time, empty the buffer list under the pass. The pass then reads the next of a null list
  (`xaudio2_7.dll+0xE8DD`, read of 0x2C), and XAudio2's thread dies: no game sound from then on,
  and "can't allocate sound_instance_proxy" in the log (the owner's game, 2026-11-20 and 11-22).
  A pass that starts after the Stop does not mix the voice. The wait is a quarter second at most;
  after that the flush goes ahead as before and the log says so. The rebuild stops the old
  sources and waits for the running pass the same way before it destroys them.

New engine-function rows: `engine_xaudio2_create` (0x5A640, cdecl), `engine_process_sound_orders`
(0x59DD0, stdcall), the imports `engine_co_create_instance` (the delay-loaded slot 0xAF0064),
`engine_heap_alloc`, `engine_get_process_heap`, `engine_heap_free`. Sound only: no row in
`../crates/session/src/v026g/simulation_changes.tsv`. The evidence and the spec:
`../docs/notes/audio_device.md`.

Checked: `test_audio_device_026g.c` (its header has the command; i686 gcc, ASan/UBSan) runs the
core against a made-up XAudio2 that keeps XAudio2's rules: the game's graph rebuilt the same after
a lost device and a new default, nothing on the same default or a communications one, kept and
retried with no device or no engine, every buffer ending once, everything given back at the end.
The exe built and its three sites disassembled. **Not run in a game.**

## A world up to 0xF000 bytes, its sections on the heap (patch 98, unreleased)

A 10v10 bot match of revision 47 stopped every game in it: twenty players
and some 93 buckshot pellets in flight made a world of 33.3 KB, and
`game_state_history_item::hash` (0x325150), which serializes the world into
0x8000 bytes of its stack with no allocator for every hash report, asserted
in `mutable_buffer::reallocate` (0x7AB70, "mutable buffer overflow"). Behind
it, the history item's bullets section holds 0x2400 bytes inline (about 133
bullets in flight), so two full-auto buckshot shotguns overflow it in
game_world_core::serialize.

- hash(): 0x325176 `mov eax,8000h` and 0x32519D `mov dword [ebp-0Ch],8000h`
  (the stack allocation and the buffer's capacity) become 0xF000 (every full
  build): what the upload's u16 total holds, 128 chunks. The upload's own
  buffer (`snapshot_upload_026g.asm` `BUFFER_SIZE`) is 0xF000 too, and so is
  the 0xE8 handler's unpack buffer (0x27C059 and 0x27C07C, the same two
  immediates), so the server keeps every world packed
  (`COMPRESSED_SNAPSHOT_BUFFER`): a raw world past 0x8000 bytes would be some
  100 parts, each holding one of the client's 256 pool packets until it
  completes. The game thread's stack is 8 MiB; on_hash_mismatch takes
  0x10000 bytes of it.
- The sections (with the late join): a jump at the end of
  `game_state_history_item::construct` (0x3246C0, its last store) to
  `world_sections_026g.asm`, which gives each of the six world sections'
  buffers (bullets, statistics, objects, physics, rules, effects) the global
  multithreaded allocator (0xA8001C) and a block of its inline capacity
  (through reallocate). They then grow as any buffer with an allocator does;
  the item's destructor already frees such a buffer. Nothing reads the
  inline bytes but through the buffer's data pointer, so the item's layout
  stays.
- Patch 87 (crate `world-frame`) refuses a body over 0xF000 bytes instead
  of a section over its inline buffer; the match server reassembles uploads
  of up to 0xF000 bytes (`upload::MAX_TOTAL`, the transport's
  `MAX_SNAPSHOT_TOTAL`).

Worlds are byte-identical: nothing a match computes changes, no row in
`../crates/session/src/v026g/simulation_changes.tsv`. What stays: a world
over 0xF000 bytes (some 550 bullets with twenty players), a player state
over its inline 0x1000 (none past 0x3A8 seen), and the objects item's
second, unserialized buffer (inline 0x2000 at 0xBDF58, which
game_world_core::serialize fills each tick). `../docs/notes/client_patch.md`
section 3.66 has the evidence. `check_world_sections_026g.py` runs the
constructor, the sections' writers, hash, deserialize and destroy of both
exes on made-up items: the rev47 world (0x818A bytes), 300 bullets with
twenty players, a world over 0xF000, and a packed 0xE8 of a 0xA014-byte
world through the whole handler with the game's own decoder. **Not run in a
game.**

## A bullet meets a player where he stood when it crossed him (patch 103, unreleased)

Bullets are ticked on the 50 ms grid only (`bullet_manager::tick` 0x321D10): at a grid step a
bullet's one ray spans its flight since the last step, and every player is tested where the step
left him, up to 50 ms after the bullet passed (25 cm at a run). The patch (the Rust patch
`subtick_hits`, one lohook at `bullet.ray_traced` 0x32D627, first of the chain the ragdoll and the
lamps share) tests each player near the ray where he stood at the ms the bullet reached him: the
game's own hit time of the ray's point nearest him, and back along his character controller's last
step (`m_last_pos` to its position, world state) by the share of the step since then, at most the
step's whole move. A ray whose closest hit the game gave is a hit model is traced again for the
level alone (the game's ray_test, mask 8), then each body near the ray is tested by Bullet's
rayTestSingle (0xA02D0) through the game's own closest-ray callback (0x75B40, its filter and its
hit model delegate) at a copy of its transform: nothing of the physics world moves. With no player
moving near the ray the game's result is left as it is. The rules: `../docs/notes/subtick_bullet_hits.md`;
the evidence: `../docs/notes/client_patch.md` 3.67.

It changes what a match computes: a row `next` in `../crates/session/src/v026g/simulation_changes.tsv`.

Checked: `cargo test` (the crossing time, the share, the clamps, a split step, a bullet spawned in
the step, a ray of no length, the clock's wrap, the controller's move in the game's frame); `check_subtick_hits_026g.py` (and under
`align_probe_026g.py`): check_collision's ray test from 0x32D5E5 to 0x32D631 in both exes on
made-up spheres, the game's own Bullet code end to end; a still target byte for byte the
original's, also with players moving far from and near the ray; a target moving across the ray
that the original misses is hit as the original hits him standing where he stood; walls in front
and behind, the shooter's own body, a target spawned in the step or dead, a step in parts, a move
along the game's +z put back behind his step's end (the controller's positions are Bullet's, z
negated) and a diagonal one; every byte of the made-up world the same after the run. `check_ragdoll_026g.py` and
`check_lamps_026g.py` (the site's other hooks) pass. **Not run in a game.**

## A thrown grenade stays above the ground (patch 105, unreleased)

Grenades often went through the ground where they hit it (players' reports,
2026-11-04). Stock 0.26g: `grenade_core::load` (0x303890) gives the grenade a
0.05 m capsule and continuous collision with a swept sphere of 0.01 m; vostok's
`integrateTransforms` moves a body whose sweep hits to the sphere's time of
impact, which leaves the capsule 4 cm or more inside the level's one-sided
collision mesh, and its contact then often pushes it through. `GRENADE_CCD`
(0x303A13) loads the 0.04 of 0xA2D7DC instead of the 0.01 of 0xA2D774 (8
bytes, the same instruction; its base relocation stays): the sphere is inside
the capsule with a centimetre to spare and the capsule stops at the surface.
A simulation of the game's world, step and body over vostok's Bullet 2.79
(`grenade_ccd_sim.cpp`, removed 2026-11-26, in the git history) loses 10 to 23 % of throws under the ground stock and
none of 4700 with 0.04; a grenade rolls on about half as far after it lands
(stock, the sunk capsule was pushed back out with speed). What a match
computes changes: a `next` row in
`../crates/session/src/v026g/simulation_changes.tsv`.
`../docs/notes/grenade_ccd.md` has the evidence. Checked: the self-test's general rules
(`test_writes`: the declared write, its relocation; until 2026-11-06 its own check 105,
`test_grenade_ccd`) and the late join's site and relocation checks.
**Not run in a game.**

## Chat text follows the keyboard layout (patch 107, unreleased)

Under Wine, Alt+Shift never reached the chat (the owner's report, 2026-11-05, Wine's Wayland driver
under niri). `keyboard::translate_text` (0x3B92D0) types a key on the engine's logic thread with
`GetKeyboardLayout(0)`, that thread's layout. The window procedure (0x181E0) gives the logic thread
a new layout with `ActivateKeyboardLayout(hkl, KLF_SETFORPROCESS)`, and only while a text input
has the keyboard: it drops a layout request otherwise. Wine ignores the flag, so the logic thread
keeps its first layout. With the X11 driver this does not show (its text ignores the layout); with
the Wayland driver the chat stays in the US layout.

**The patch** (the Rust patch `keyboard_layout`, three lohooks, `sites_026g.tsv`): the window
procedure records the HKL of every WM_INPUTLANGCHANGEREQUEST (`window.lang_request`, 0x1835F)
and WM_INPUTLANGCHANGE (`window.lang_change`, 0x183E3), before the game's text-input check, in one
atomic. translate_text types with it (`keyboard.text_layout`, 0x3B92E2), or with the thread's own
until one is recorded. X11: unchanged. Wayland: Alt+Shift switches the chat. Windows: a switch made
outside a text input carries over to the next chat. Nothing a match computes. The rules:
`../docs/notes/keyboard_layout.md`; the addresses: `client_patch.md` 3.68. Checked with
`check_keyboard_layout_026g.py`; not run in a game.

## The console follows the keyboard layout (patch 107, unreleased)

The `~` console never typed the layout's text (the owner's report, 2026-11-17): its text edit's keys
(`insert_char_action::execute`, 0x34B4D0) type a fixed character or the first letter of the key's
DirectInput name, which Wine's Wayland driver gives as a keysym (`Cyrillic_tse`: `c` for every
key), and the window procedure dropped Alt+Shift while it was open. Four more lohooks in patch 107:
`console.char_typed` (0x34B4DA) types the keyboard's `translate_text` (0x3B92D0, the chat's call)
when the console font (Windows-1251) has the character, else the game's own; `console.opened`
(0x1C77E) and `console.closed` (0x1C7D3) keep one atomic; `window.lang_focus` (0x18365) passes a
layout request to DefWindowProc while the console is shown. Nothing a match computes. The rules:
`../docs/notes/keyboard_layout.md`; the addresses: `client_patch.md` 3.68. Checked with
`check_keyboard_layout_026g.py`; not run in a game.

## The keypad types its digits in every layout (patch 107, unreleased)

In the Slovak layout the private room's PIN took no keypad digits (a player's report, 2026-12-06).
With NumLock on, `keyboard::translate_text` (0x3B92D0), which makes the text of every movie's
text field, moves a keypad digit to the digit row's key (0x3B9230) and types that key's text in the
layout: `+ľščťžýáíé` in the Slovak one (letters in the Czech and French ones too), which a number
field drops. One more lohook in patch 107: `keyboard.numpad_text` (0x3B9301) types a keypad digit's
digit, as every Windows layout does. Every text field and the console alike; nothing a match
computes. The addresses: `client_patch.md` 3.68. Not run in a game.

## The desktop's moved keys (patch 110, unreleased)

Since revision 49 (#1240, Wine's Wayland driver under niri) a key the desktop moves does not move in
the game: with xkb's `caps:swapescape` the Caps Lock key stayed Caps Lock. The game reads the
keyboard through DirectInput's buffered events (keyboard::execute, 0x3B8D20). Wine's X11 driver
made each key's scan code from its keysym, so moved keys arrived moved; the Wayland driver gives the
physical key's scan code (`key2scan` of the evdev code) and its virtual key from a fixed QWERTY table,
so neither DirectInput nor WM_KEYDOWN sees the move. Only the layout's key names (each physical key's
keysym, `GetKeyNameTextW`) and its text say it: under `caps:swapescape` the Caps Lock key is named
`Escape`.

**The patch** (the Rust patch `key_remap`, one lohook, `sites_026g.tsv`): at `keyboard.events`
(0x3B914B, after GetDeviceData, before the loop that sets the keys' states and before process), each
event's key among the 14 function keys (Esc, Backspace, Tab, Enter, the Ctrl, Shift, Alt and Windows
keys, Caps Lock, Menu) becomes the function key its name says; letters and digits stay physical, as
on Windows. The names are DirectInput's (the game's own get_dik_name, 0x3B9C00) in the layout patch
107 recorded, lent to the polling thread for the reading (`ActivateKeyboardLayout(hkl, 0)`, then its
own back), once a layout. Under Windows (no `wine_get_version` in ntdll) and before a layout is told
nothing moves. X11: the names are the moved keys' own, so nothing moves twice. Each client's own
keys: nothing a match computes. The rules: `../docs/notes/keyboard_layout.md`; the addresses:
`client_patch.md` 3.69. Checked with `check_key_remap_026g.py`; not run in a game.

## The mouse look's pitch: 16:9's at every window, and "Lock vertical sensitivity" (patch 112, unreleased)

Players' report (Discord suggestions, 2026-11-03): the mouse is right only at 4:3; at 16:9, looking
up and down is slower than turning. `player_input_handler::on_mouse_move` (0x240200) turns the yaw
by x × π/180 × s radians and the look pitch by y × π/180 × s × h/w × 3/π units (h/w is the render
window's). A unit is 60° of view up and 67.5° down (the look clip `on_site_camera_look`, linear on
each half; decoded again). So the pitch turned 0.75 of the yaw at 4:3 (0.84 down), 0.5625 at 16:9
and 0.42 at 21:9. 0.69d0 keeps the same formula.

**The patch** (the Rust patch `mouse_pitch`; `sites_026g.tsv` `mouse.pitch_step`,
`mouse.death_pitch`): a lohook at on_mouse_move's pitch step (0x2402E9, 18 bytes), and the owner's
design (2026-11-05) in Settings, Controls, under Mouse sensitivity: "Lock vertical sensitivity"
(ticked by default) over a slider "Vertical sensitivity".

- **Ticked (locked):** the stock formula with h/w fixed at 16:9's 0.5625 at every window. A 16:9
  window turns bit for bit as the original game; every other window gets 16:9's feel (4:3 25 %
  slower vertically, 21:9 +33 %). The death camera and the warmup camera use the same constant.
  The greyed slider shows Mouse sensitivity × 0.5625 (1.25 → 0.70) as the main slider is dragged.
- **Unticked:** exactly 1:1. A count's pitch radians equal the yaw's at the vertical value. The
  factor is 1 while the local player's look pitch is up, 60/67.5 while it is down, and π/3 in the
  warmup camera's orbit; the death camera's pitch step equals its yaw step. Unticking starts the
  value at what the greyed slider showed.
- **Storage:** `srp_mouse_vertical_locked on|off` (on by default) and `srp_mouse_vertical`, in
  user.cfg. They are registered at `configs.start` and answered at `options.callback`
  (`root.srp_check_option`, `root.srp_slider_option`), and read once per move into one enum,
  `Pitch` (`Same` | `Split`).
- **The menu** (main_menu: `SrpMouseVertical`, `Settings.layoutControls`): Invert mouse and the
  Lobby keys move down under the new rows. The Chat keys move to the right column under the
  game-key list, which scrolls. The owner has not yet decided on this layout.
- The input carries the turn, not the mouse's counts: nothing a match computes changes.

The rules and the decoded clip: `../docs/notes/mouse-pitch.md`; the addresses: `client_patch.md`
3.70. Checked with `check_mouse_pitch_026g.py`, `check_death_camera_026g.py`, selftest checks 112
and 46, `../scripts/hud-options/check.sh` and `cargo test`. Not run in a game.

## Native deserialization bounds (patch 115, unreleased)

Extracted from PR #478 into generated hooks on the current Rust framework.
A missing FSM state skips its virtual reader; an anomaly id outside its state
vector takes the native no-state path; an artefact id outside the world registry
takes the native null-object path. Valid ids execute the original instructions.
These guards also cover item bodies whose format cannot be walked statically.

A dead selector's death animation (F5 of the packet-fuzz campaign): a carried
weapon's or battery's `player_logic_dead_state` saves `m_animation_index`, and the
world brings it as any byte. `get_death_animations` 0x338280 (called by
`on_animation_end` 0x3384E0 and `selected_animations` 0x338540) indexes the set's
`death` (+590h) and `death_hud` (+A20h) lists with it and takes a reference through
each slot, with no bound: a crafted world made every receiving client read past
the lists and write through what it found. The guard at its entry
(`deserialize.death_animation`) turns an index past either list's length (+594h,
+A24h) into 0, the first death animation; an index in the lists runs unchanged.
The lengths are the set's own (rifles 2, pistols 1, the battery carrier 1;
death-poses.md), so the bound follows the content and no world is refused for it.

A double-barrel's or pistol's fire animation (F7): their fire states (one
`weapon_and_hands_expression` 0x30F830; the deserialize the game runs is the
sound wrappers' 0x252B20, vtables 0xA05150 and 0xA05248 +14h, the bare
classes' 0x310200 is never called) save
`m_weapon_animation_index` (+16Ch), the world brings any byte, and the
presentation, run every frame for every player in view, takes a reference through
`[state+164h+index*4]` (0x31ECF0, `lock xadd [slot+0DCh]`). The state holds two
fire animations there (both constructors make an array of 2): a layout, not
content. The guards at the load's store (`deserialize.fire_animation_sound`,
0x252B48, the live one; `deserialize.fire_animation`, 0x310224, the bare
class's) store a byte past them as 0, the first, so the game also never uploads it again;
0 and 1 are stored as read. The world check refuses any other byte as well
(`FireAnimation` in srp-validate): in 44,117 worlds of 100 rev56 recordings the
3,340 such states hold 0 or 1 only.

A throw's grenade (F8): the throw grenade state saves `m_grenade_index` (+180h,
0FFh none), the world brings any byte, and two readers index the set's grenades
(`[set+268h]` to `[set+26Ch]`) with it with no bound: `is_ready_for_transition`
0x33A650 reads `[grenade+154h]` (0FFh is its only test), and the throw 0x33A770
hands it to `grenade_set_core::throw_grenade` 0x30A250, which takes a reference
through the slot (0x2E9040, `lock xadd [grenade+0F0h]`), 0FFh included. The
set's size is content. At is_ready (`deserialize.grenade_ready`, 0x33A66D) an
index past the set's grenades, or a state with no set, takes the native 0FFh path
(not ready); at the throw's entry (`deserialize.grenade_throw`) only an index of
one of the set's grenades throws, anything else returns (0x33A7DD). The rev56
corpus holds 0..3 only. The set is whatever item the profile slot the world
names holds (deserialize 0x33A5AB, no type test), so both guards first check
its vtable is a grenade set's (`grenade_set` 0xA0B56C, `grenade_set_core`
0xA14824); any other item has no grenades. So does every other reader of the
throw's set and of the inventory's selected grenade slot (`m_grenade_slot`,
the world's too), each taking an item that is no grenade set (or none) as no
set:
- the pull substate's initialize (`deserialize.grenade_pull` 0x3103CF): no
  pull (the index 0FFh) unless a grenade set's own pull_pin index (a stacked
  set's amount-1, the world's amount; 1 otherwise) is one of its grenades;
  pull_pin 0x30A120 would take a reference through the slot past them and call
  through `[[set+250h]+174h]`;
- the idle substate's check 0x310450 and the throw state's 0x33A730
  (`grenade_idle` 0x310465, `grenade_choice` 0x33A73F): the set's slot as none
  (17h) instead of `[set+254h]`;
- the serialize (`grenade_serialize` 0x33A51B): the slot byte 17h;
- can-throw 0x2E4090 (`grenade_can_throw` 0x2E40BF): cannot, instead of
  calling the slot item's vtable +64h (null not tested) and 0x30A090 on it;
- attach_grenade 0x33A7E0 (`grenade_attach` 0x33A7F5), the throw's
  initialize: no set, instead of the slot's item (17h read the artefact slots'
  pointer at +168h as an item and counted a reference into the inventory).
The server refuses both at the source: a throw's grenade slot and the
selected grenade slot must hold a grenade set of the player's kit
(`TailGrenadeSet`, `TailSelectedGrenade`).

An animation to wait for (F6): every animation-end-aware weapon state saves
`m_index_of_animation_to_wait` (+134h, 0FFh none), the world brings any byte,
and the callbacks (`on_animation_end` 0x30DB60, the throw substate's 0x310680,
the melee state's 0x310CF0) compare the ending clip with
`[[state+130h]+index*4]` with no bound. `[state+130h]` is the state's own
animation handles, in the object, which its class's `register_animations`
(vtable +1Ch, kept by every derived class) walks: 4, 5, 9 or 10 of them (seven
registrators, 30 classes by RTTI). The game's own picks stay in them (0..9).
But real worlds carry indices past them: the show state saves 63, 205, 220 and
others (7,570 of 68,366 rev56 show states; LIKELY never set, as no constructor
stores +134h). Past the handles, the native compare reads what lies after the
object, different in every game, and faults at a page's end. The guards
(`deserialize.wait_end` 0x30DB7D, `wait_throw` 0x310692, `wait_melee` 0x310CF0)
take an index past the state's handles (or a state of no known layout) as no
match, the compare's own failed path. An index in them runs as before.

A weapon's ammo ids: `weapon_core::deserialize` 0x2E3490 reads
`m_current_ammo_id` (+5B1h) and, for an ammo list of two or more, `m_next_ammo_id`
(+5B2h) as any byte. Both index the weapon's ammo slots (+5ACh, an array of the
+5B0h inventory slot indices `set_ammo_slots` 0x2E41D0 makes), and the slot found
indexes the inventory's slots (+10Ch), taking a reference on its stack, with no
bound against +5B0h: the load itself (0x2E3528), the switch's end in
`weapon_core::tick` (0x2E0A91) and the other readers (0x2E2AA3, 0x2FC77B, 0x2FDD02,
0x2FE04B). The world check bounds a kit's gun's ids by its list
(`TailWeaponAmmo`); a picked gun's list (patch 85) is the one the picking game made
of its own slots (the stacks it placed, at most eight), which the stream does not
say, so the check bounds those ids by eight. The guards at the load
(`deserialize.ammo_current` 0x2E3513, `deserialize.ammo_next` 0x2E35ED) store an
id of 1 or more that is not under the weapon's own +5B0h as 0, the id a spawn gives
(0x2E421B); 0 and every id in the list are stored as read. A weapon's magazine
(`m_ammo_in_magazine`, +5E5h) is read as any byte too, and the double-barrel's idle
`get_weapon_lexeme` picks one of its state's three handles by it (0x30F274, a
reference taken through the slot at 0x31ED1A): `deserialize.magazine` 0x2E34F5
stores more than the capacity (+5E4h) as the capacity, what the game itself holds.
Its fire-queue type (`m_fire_queue_type`, +5E6h) indexes the n-byte array of
fire queues (+5E0h, n at +5E7h, both from `load_config_parameters` 0x30ACE9) in
`weapon::draw` 0x2450C6 every frame and in the fire state (0x30E94C, 0x30EA6D,
0x30ECE3): `deserialize.fire_queue` 0x2E3504 stores one not under n as 0.

`check_deserialize_guards_026g.py <stock exe>` compares valid reads with stock and
checks invalid/empty tables at all four stack alignments (1,596 cases; the death
animation's: the stock faults past the lists, ours plays the first; the fire
animation's, entered through each of the four vtables' deserialize: the stock
stores the byte, ours stores 0 as the stock does with 0;
the grenade's: the stock faults in is_ready and in throw_grenade's reference past
the set, ours is not ready and returns from the throw with the registers as they
were, and a grenade of the set runs as the stock to throw_grenade; a weapon in
the grenade slot: the stock reads it as a set, ours does not; each other
reader of the set and of the selected slot, entered through the real caller
(the sound wrappers' and the throw state's vtables, can-throw's entry), a grenade set as the stock, a
weapon, an empty slot and 17h as no set where the stock faults, calls the
item or counts a reference into the inventory; the animation to
wait for: every one of the 30 classes, its table ending at a page's end, at each
callback that serves it: in its handles the stock's match and no match, past
them the stock faults and ours is no match; the ammo ids: lists of 0, 1 and 3
slots ending at a page's end, in them as the stock, past them the stock's load faults
(the current id) or stores the byte (the next), ours stores 0 as the stock does with 0). The i686
patch crate's i686 tests and Clippy pass. No release revision is reserved.

## A presenter ignores an effect it does not hold (patch 117, unreleased)

The 2026-11-06 crash (rev50, `abort` from the allocator under
sound_game_effect_presenter::on_event 0x2A9EF0). `base_player::remove(1)`
(a respawn, a departure, a snapshot's kit change) clears the player's
presenter (0x2DA81C, vtable +4) while its game_effect_player plays on; a
damage zone stops its effect on the player when its sensor sees the player
gone, the tick after (damage_zone_core 0x31A210 -> game_effect_player::stop
0x2DE350). The sound and particle presenters' `on_event` search their
entries for the effect and erase the one found; a search that finds none
leaves its index at -1 and the erase starts one entry before the list: the
sound presenter's own fields are released as an entry (the word at its
capacity pointer's +28h counted down, its random seed at +10h freed as an
effect reference: the crash), the particle presenter's likewise; the sound
presenter's update reads entry 0. The patch (`effect_presenters`, three
lohooks after the searches) returns from `on_event` when the search found
nothing, with a line in `srp_patches.log`; the native code runs unchanged
when the entry is there.

The 2026-11-27 crashes (rev74, three reports of one player in 70 minutes,
`ACCESS_VIOLATION (read of 0x00000030)` at 0x2AC94D while reading another
player's state; each run's last line the particle stop ignored above). A
particle presenter's `deserialize` 0x2AC870 links each saved entry by
`resolve_link` 0x2DDA80, which matches the entry's resource against its
player's effects and keeps the last it meets: two effects of one resource (two
copies of an artefact kind glowing at once, more often since rev74's copies
fire past the native counter) come back with both entries on the last. That
effect's stop empties every entry it matches (0x2AC6C0 at 0x2AC615) and erases
only the last (0x2AC678); the second effect's stop finds none (ignored). The
emptied entry has no resource, so `serialize` 0x2AC720 writes it with no link,
and its next read (every rollback) finds no effect and reads the effect's
+30h at 0. A fourth lohook (`effect_presenter.particle_read_entry`, 0x2AC92B)
passes such an entry's two floats over and goes on with the next, with a
line naming its resource (0 for an emptied entry); an entry whose effect its
player plays is read as before.

`check_effect_presenters_026g.py <stock exe>` runs both presenters (made by
the third-person presenter's constructor) on a stop and an update of an
effect they hold and of one they do not, and the particle presenter's
deserialize of an emptied entry and of one of a resource its player does not
play, in the original and the build, at the four stack alignments (128
cases, two emptied entries in one stream among them): the original frees the seed, faults or erases before the list, and
faults at 0x2AC94D on the read; the build returns and changes nothing, and
reads the stream to its end with no entry; a held effect's stop and update,
and a played effect's entry from the read's site, are the original's byte
for byte. Not played.

## Room for a presenter's particle effects (patch 122, unreleased)

The rev52 and rev53 crashes (four reports, 2026-11-07/08): the engine's
assert "buffer overflow" in
`vostok::buffer_vector<survarium::particle_game_effect_presenter::effect_data>::push_back`
(0x2ACC20, int3 0x2ACC7F), from an artefact's activation
(`artefact_base::effect` 0x313350 -> `game_effect_player::add` ->
the third-person presenter -> `on_event` 0x2AC400 -> push_back at 0x2AC695),
on another player's list (place 2 at 04:44, place 16 at 00:10-00:13; the
game world's presenters are at a fixed place, the static 0xA96860 + 22BCh +
place x 220h). A particle presenter keeps its list inline, room for six
entries, and nothing grows it; patch 111's glows put more on a player.

Only some games reach the seventh: the leg quarters are shown by a game whose
local player has Artifact Sight, or that has no local player (a spectator, a
replay); every other game holds only the player's stock effects. The rev64
reports of 2026-11-18 (three crashes of one game in one match, 19:22-19:26
+03): in the dumps place 13's list held five quarters and one artefact
effect, the seventh its next activation; the reporter's own first-person list
held its own quarter.

The budget (the owner, 2026-11-08): a player can show 6 artefact glows (one
leg quarter a copy; with Resonance's shared copies up to 4 a kind, 12), 3
activations and Forest Protection's at once: 16 from our patches, the stock
effects beside them. 32 leaves room for both.

The patch (`particle_room`, five lohooks):

- `game_world.first_person_presenter_made` (0x1F6884, EBP the world, its
  presenter +1D98h) and `game_world.third_person_presenter_made` (0x1F6B14,
  EAX each place's presenter): as game_world's constructor builds them, the
  list's begin, end and capacity end point at a room of ours, 32 entries,
  from the process heap. One room a presenter, kept by its address in a
  table of 64 and never freed: game_world is a static object, so it builds
  its presenters again at the same addresses and they get their rooms back.
  The lobby's presenters (lobby_menu, lobby_character) keep their six.
- `effect_presenter.particle_read_room` (0x2AC8A6): a world's load
  (`base_player::deserialize` -> the presenter's vtable +0Ch ->
  `particle_game_effect_presenter::deserialize` 0x2AC870) pushes the saved
  entries into a local list of six on its stack: a presenter with a room
  reads into the room's second half (32).
- `effect_presenter.particle_swap` (0x2ACD00): deserialize then swaps its
  local with the presenter's list through a stack room of six and three
  assigns (0x2AD360) that check no capacity; the patch swaps the two lists
  in place, entry for entry (each moved whole, its references counted as
  before), and returns. A presenter has the same room on both sides (32 and
  32, or the game's six and six), so neither overflows.
- `effect_presenter.particle_start` (0x2AC686, EBX the presenter): `on_event`'s
  play, before its entry is made. A full list (the 33rd; the 7th of a
  presenter without a room, the lobby's too) takes no entry: the site leaves
  through on_event's return (0x2AC6B3) with a refusal line, and the effect
  goes on without its particles on that player, where the game asserts.
  Patch 117 makes the presenter ignore the stop and the updates of an effect
  it holds no entry of. A stopgap for what the budget did not count, not the
  room itself.

The table full or the heap empty: the presenter keeps the game's six, with
a line in `srp_patches.log`. A saved presenter is about 17 bytes an entry
(flag, effect, a word, two floats), in the history item's second buffer,
which is not uploaded or hashed: 10 more entries a player is about 170 bytes.

`check_particle_room_026g.py <stock exe>`: the constructors, then the sites,
in the original and the build: the original keeps six and its seventh push
reaches the assert; the build holds 32 (the 33rd reaches it), the same room
again for a presenter built again; deserialize's local in the room or the
frame's six; six and four swapped to the byte as the original; twenty and
ten swapped in place, where the original writes past its stack room; a play
from its site in on_event's frame: with room both go on with the same
registers, with a full list (32 in a room, six without one) the original
goes on to the push that asserts and the build returns as on_event does, its
list as it was, one line in the log. At the four stack alignments (248
cases). Not played.

## Match-message checks (patch 114, unreleased)

Before dispatching a server message, the client checks fixed lengths, player
indices, relayed input numbers and compressed-output bounds with `srp-validate`.
A refusal consumes the payload and skips its native handler through the existing
dispatch exit. It does not close the match. Bad world/handshake envelopes request
recovery through patch 97; other bad messages are discarded. Valid messages follow the original dispatch table. The hook precedes the
id subtraction, avoiding the table jump's base relocation.

This checks the 0xE4 envelope and late-join proposal header; the existing late-join
validator still checks its profile. It does not yet connect the shared static
options parser to the decompressed 0xE4 reader. The server does not emit 0xED/0xEE
batch inputs; those remain refused, as in the source PR.

Validation: 112 native dispatch cases, the i686 patch tests, current server encoder
regressions (including Blackout, late join and pickup commands), and Clippy.

### Semantic world checks (extension of patch 87, unreleased)

Both existing load hooks now use `srp-validate` for the player, bullet,
statistics, rules, physics and effects checks. They read mode, battery count and
respawn count from the live core's rule objects. Research is identified by its
owned native rule type 5, so no relocated vtable address is hardcoded. Missing,
duplicate or malformed rule context refuses the load.

The shipped frame parser still owns framing, and patch 85 still prepares pickup
resources after acceptance and before native deserialization. Unknown profile,
inventory and map-object layouts are not guessed into restrictive bounds; the
native per-object bounds remain at their readers. This is not a complete parser
for every opaque native item body.

`check_world_check_026g.py --drift <srp-validate drift_dump.tsv>` compares host and
i686 verdicts using the same match context. `check_world_roundtrip_026g.py` keeps
the historical TDM corpus; `--contexts <drift_dump.tsv>` supplies context for other
corpora. Pickup-only fixtures now contain valid current snapshot sections.

## Recipient recovery (patch 97, unreleased)

Deploy the server receipt support before this client. D8 capability 0x82/0x83
negotiates application-level load receipts; old 0x80/0x81 clients retain their
existing server behavior. A transport ACK alone does not admit a new recipient.
After native world deserialization returns (0x27C116), the client sends Loaded;
a refused world sends Rejected without changing simulation state. The server
retries only that connection with a newer generation, at most once per second;
a missing receipt triggers a retry after two seconds. Corrupt E3/E4 envelopes
request a resend of that connection's pending handshake.

Receipts use a distinct impossible E0 upload prefix, match seed and generation.
Stale, duplicate and unsolicited receipts cannot reset another player or accuse
a donor. A receipt is sent once per event, never dropped for time: a world's
Loaded or Rejected once per generation (a flood of one corrupt world sends one;
the next generation's refusal goes at once, however soon), a Rejected handshake
once per refused E3/E4 (not for a refused late-join proposal), and an Unreadable
for a world whose generation cannot be read (its reader outside its buffer, or no
byte), both numbered 1, 2, ... on their connection in the generation byte; the receipt rides E0, which the transport
resends every 500 ms until acked, and the server tells a copy from a new refusal
by that number or generation. A receipt the packet pool has no room for waits (the
newest only) and goes on the next frame with room (`game.tick`, order 2). Every
refused message and world gets a line in `srp_patches.log`: at most one a
second for the game, each counting the refusals since the last line
(`vostok::log::refusal`). The server logs each refused world or handshake a
client reports, and each receipt it ignores, the same way.
The existing packet-pool reserve is checked before allocation. Match close
(0x27A790) clears the owner; reused pointers/seeds cannot retain a stale budget.

`check_packet_recovery_026g.py` exercises 2,000 malformed messages, recovery,
post-deserialize receipts, early handshake, full pool and teardown. The server
suite covers first worlds, resyncs, lost reports, repeated refusal, forged/stale
reports and subsequent successful play. This is not a transport flood defence
or a replacement for a real-match release-candidate test.
## The hud's kits and cursor (patch 113, unreleased)

The owner's two reports (2026-11-06), both before a match's start, with the kits shown:

- **The last match's kit on the tab.** A match where kit 2 was picked, then the next match: kit 2's
  tab chosen, kit 1 played. The hud (`game_world_ui`, inside the game's one game world, game+18h+1FCh)
  lives as long as the game, and its kits' state (+2DFh) and cursor (+2DCh) are written only by its
  constructor, `show_profiles_selector` (0x2383B0) and `show_cursor` (0x23A930). Patch 31 keeps the
  kits shown until play, so a match that ends with them shown (left before the start, dead at the
  end) leaves +2DFh set. The next match's `show_profiles_selector(1)` then returned at once
  (0x2383C7), and its `root.select_player_profile` with the place's next kit (0x238422, from
  0x1F8120: the lowest loaded kit at a match's start, `../docs/notes/match.md` section 19) never ran;
  the hud movie, the last match's too, kept that match's tab.
- **Esc doubled the cursor.** Esc (`game::activate_main_menu`, 0x1EDBC0) shows the main menu
  (`game_options`, game+57F4h, shown +44h) with a cursor movie of its own (+10h). The hud's cursor
  movie (+0Ch, in the game world's scene) stayed drawn under it, still, where the mouse last was.

**The patch** (the Rust patch `hud_cursor`, four lohooks, `sites_026g.tsv`):

- `hud.initialize_match` (0x234880, once a match; the late join's rebuild enters at 0x234E71): the
  cursor hidden (`show_cursor(0)`) and +2DFh 0, as the constructor leaves them. The hud movie's
  `HUD.reset`, which initialize_match invokes at 0x234AE8, hides its kits too
  (`show_profiles_selector(false)`, as its constructor). The match's first showing of the kits is
  then a whole one, with the right tab.
- `options.activate` (0x200F50): a closed menu about to be shown with the hud's cursor shown
  (+2DCh), in a match or not, takes its movie off (base_game_scene::hide_movie 0x23DC70). activate
  returns at once when the menu is shown already (0x200F62), and so does the patch.
- `hud.cursor_movie` (0x23A992): while the menu is shown, `show_cursor(1)` (a death under the menu,
  the kits again) writes its flag but does not show the movie.
- `hud.cursor_hide` (0x23A9B0): while the menu is shown, `show_cursor(0)` (a spawn under the menu,
  the next match's start) writes its flag but does not take off the movie, which is not there.
- `options.deactivate` (0x201040): a shown menu about to close gives up a key its settings await
  (below, "The menu's own cursor"); then, with the hud's cursor shown, it puts the
  movie back (show_movie 0x23DC00), over a running match and at its end alike (a match's end clears
  +D4h, then closes the menu: 0x1F952B, 0x1F956D).

So the hud's cursor movie is in the game world's scene exactly when +2DCh is set and the menu is
closed, as in the original without the menu. The hud's flag is the game's throughout, so the mouse
goes where it went. Nothing a match computes. Checked with `check_hud_cursor_026g.py` (each site
against the original, and the game's orders of calls on a scene's movie list), `cargo test` and
clippy. Not run in a game.

**The crash it had (rev51 to rev54, exe+0x14EE8D).** The first build took the movie off only over a
running match and put it back only over one, so a match that ended under the menu (Esc over the
kits or the death screen, then Leave, or the match's end) left +2DCh set with the movie off the
scene; under the menu, show_cursor(1) set the flag without the movie, and show_cursor(0) ran the
stock hide. So the next `show_cursor(0)` after a match's end (the next match's `initialize_match`)
or under the menu (a spawn, the start of play) took off a movie the scene did not hold. The scene's remove_movie (inlined in world::hide_movie 0x118FE0, as 0.21d's
scene_view::remove_movie) erases what std::find (0x3C5510) returns, and for a movie not there that
is the end: buffer_vector::erase (0x15EE30) then copies from end+1 until it meets the end, which it
never does, and writes through the list's inline buffer until it meets a word that is not a pointer
(write to 0x17789 live on rev52, 2026-11-07; to 0x2A2 locally on rev54, 2026-11-09). Both on the
render thread at dispatch_callbacks (0x1024F3), about 0.2 s after a match's players were made. The
local full dump: the scene (game world +8, 0x41194868) holds the hud movie and the player icons
(begin 0x411B25A4, end 0x411B25AC, buffer of 32), the command's movie is the hud's cursor movie
(hud +0Ch, 0x7C1214D8), +2DCh is 0 (the hide had run); the server log has that game leave the match
before its start "by its own word" (the menu's Leave), then its next match's load.

**The menu's own cursor (the same crash, from the stock game).** The main menu's key-binding
settings take the menu's cursor movie (game_options +10h) off the scene while they wait for a key:
the movie's `start_bind_key` (scaleform_callback, 0x1FF889) sets the awaited action (+3Ch, 48h none)
and hides +10h (0x1FF8A9). Only a key ends the wait: on_keyboard_action (0x2015E0; Esc too, DIK 1 at
0x2010F2), on_mouse_key_action (0x2016D0) and on_mouse_move's wheel (0x2017A0) hand it to
process_key_input (0x2010E0), and finish_binding (0x2015A0) or its inline copies (0x2016FB,
0x2017D9) or a conflict's message (0x201343) put +10h back and set +3Ch 48h. While it waits every
press is the wait's, so neither Resume, Leave nor Esc can close the menu, but deactivate's other
callers can, each a scene's on_deactivate as the game switches scenes (switch_to_lobby 0x1ED23B,
switch_to_game_world, switch_to_login, clear_resources): a match's end, a kick or a lost connection
(game_world::on_deactivate, 0x1F956D) and a match starting over the lobby's menu or the lobby's
fall to the sign-in (lobby_menu::on_deactivate, 0x21D50E). deactivate (0x201040) hides +0Ch and
+10h whatever +3Ch says (0x20104D, 0x201058) and leaves +3Ch, so the second hide takes off a movie
the scene does not hold: exe+0x14EE8D, with the queued command's movie game_options+10h. 0.21d has
the same code (scaleform_callback 0x15DD31, finish_binding 0x15F5E9). No report has shown it yet:
the three local full dumps at exe+0x14EE8D (2026-11-09) all hold the hud's cursor movie (hud +0Ch,
0xA96A68) in the command, and game_options (0xA9C03C) +3Ch is 48h in each.

`options.deactivate` now gives an awaited key up before the stock close, as Esc gives it up:
finish_binding (`root.end_keybind`, which closes the movie's "press a key" message; +10h back;
+3Ch 48h), then deactivate takes both movies off. The show and the hide go to the render world in
one queue (0x1F2C0 on +200058h), in that order. So the menu's movies are in the scene exactly while
it is shown, +10h only while no key is awaited, and a closed menu never awaits a key. A conflict's
message (two actions on one key) open at the close is left as the stock leaves it: its +10h is
back already, and its OK or Cancel at the next opening still works. Checked by
`check_hud_cursor_026g.py` (steps 7 and 8: the original takes +10h off twice, the patched exe never).

## A ban's reason and end on the sign-in screen (patch 116, unreleased)

A banned account's sign-in said "You are banned. " and one of the game's 14 reasons, never for how
long, and the reasons could not say what srp bans for (pressing the players who don't farm). srp
now has its own reasons (`../crates/ban-reason`: the list, each a dictionary key
`st_srp_ban_reason_<name>` in every language, and the answer's bytes). The admin chooses it with
the ban (`Ban::told`, the admin pages' "What the player sees in the game", `release/moderate ban
--player-reason`; default "Decision of the administration."); the admin's note never reaches the
player. A ban from before the choice keeps the reason its note's words name (`BAN_WORDS` in
`../servers/login-server/src/v026g.rs`). The login server answers a banned account with the game's
closest code, then the reason's id and, for a ban that ends, its seconds left (u32 LE), in the same
TLS write. The game reads that answer with one read of at most 52h bytes and dispatches on byte 0
alone (0x37FB47), so a game without the patch shows its own reason as before. A banned address is
answered in the plain step, one byte, and gets the game's text.

**The patch** (the Rust patch `ban_time`, two lohooks, `sites_026g.tsv`):

- `login.other_answer` (0x37FB66, on_sign_in_answer_received for every answer but 08h and 25h):
  a ban's code with srp's tail keeps the reason and the end (now + the seconds, a FILETIME, or
  never); any other answer clears them.
- `login_menu.status_text` (0x21F217, set_status's join once the text is built): a ban's status
  (0Ch..19h) with a reason kept is written anew: `st_login_menu_status_user_banned`, the reason,
  then `st_srp_login_ban_forever` or `st_srp_login_ban_ends` with the end in the machine's time zone
  (`14:10`; another day `08.11 14:10`) and the time left, rounded up to the minute
  (`st_srp_unit_minutes`, `_hours`, `_days`: `29 min`, `2 h 15 min`, `3 d 4 h`). English: "You are
  banned. Harassing or team-killing players who don't farm. Ends at 14:10 (in 29 min).".

`release/moderate ban` prints the reason the player will see. Nothing a match computes. Checked
with `cargo test` and clippy (patches, ban-reason, login-server). Not run in a game.

## Resistance: isolation against anomalies (patch 109, unreleased)

The artefact tree (`../docs/notes/artefact-skills.md`). Its skills the exe computes are packed in
kit modifier 40 (`artefact_power`, read by nothing of 0.26g), parsed once (`artefact_skills::Skills`).
Resistance (502, 5 ranks): a hit of type 4..7 (toxic, radiation, fire, shock) on a part takes
its summed armour + 0.05 a rank (+5 isolation points) at `artefact.isolation` (0x32A083, after
`movss xmm0,[eax+8]`), before the piercing's subtraction and the clamp. Other types unchanged.
Onyx II: `artefact.landing` (0x2D8220, the landing's start: all it does is the fall damage) exits at its
`ret 4` (0x2D84AE) for a player with the skill and an Onyx of its containers in state 4, and for a
teammate Cascade gives such a holder's active Onyx to. Larkspur II:
at `medical.artefact` (0x313333, the actual activation; after Medic's handler) a Larkspur's holder
with the skill gets its stamina's maximum (+6C0h, current +6Ch), and so does each teammate that
activation's Cascade reached. Spring II: patch 54 gives each
Spring two reload nodes (list 13, +3D8h and +3E8h; the object 3F8h), the first linked with the
passive (new hooks at 0x311AD0 / 0x311D10), the second with the active; patch 109's entry
`artefact.spring_reload` sets their values at the passive's link (+0.05 / +0.10 with the skill, else 0).
Resonance and Cascade (bits 4 and 8, an either/or pair): one aura, read where each effect is used and never
kept: a living teammate's carried Springs, Lifebones and Onyx give a recipient their passives
within 9 m (Resonance) and their actives within 6 m (Cascade), at most 4 copies of a kind for
each, the recipient's own first. The Springs' nodes at the two getters (`artefact.shared_modifier`
0x2D5AE6, `artefact.shared_modifiers` 0x2D5C18; the kit's player found in the match of the engine
world's game's world), the Onyx before a part's protectors (`artefact.shared_protection`
0x32A020), the Lifebones at a part's regeneration tick (`medical.regenerate`, before patch 94's);
Every kind's activation (its glow on the recipients for the active's length, a Lifebone's heal) is
patch 94's Medic (`share_active`, every kind since the owner's rev51 games, before a Lifebone's only),
whose bit (modifier 43 bit 20) skill 542 sets.
The shared movement (list 4) is read only when a player's animations are selected, so at each
player's tick before tick_animations (`battery.carrier_tick` 0x2DAAD3, order 2) a change of it
since the tick before sets +33Eh (m_need_to_select_animations), as patch 94 does for Adrenalin;
each place's last 64 ticks' sums are kept, so a re-simulated tick answers as at first.
At most 4 copies of a kind count for a player, own copies included (the owner, 2026-11-07; the
stock game sums every carried copy's passive): of a player's own copies of a kind in their passive
or active, in container order, the first 4 count, the one count the sharing's room and the leg
quarters use (`vostok::artefact_skills::own`). One past them gives no passive: the getters' list
sums (`artefact.own_modifier` 0x2D5B0C, `artefact.own_modifiers` 0x2D5C46) leave out its passive
nodes (+340h, +350h, +3D8h), summing the list's other nodes as the game does and going on at the
loop's end; an Onyx's protect in its passive returns (`artefact.own_onyx` 0x312BF0, `ret 0Ch`);
a Lifebone's regeneration modifier returns (`artefact.own_lifebone` 0x312590, ECX the Lifebone,
`ret 8`). Nor its active: patch 54's `ready` (artefacts_026g.asm) asks the entry `artefact.fire`
(cdecl: the copy, its fires pushed 1, made 0 for one past the 4), so a press fires at most the 4
that count, a fifth stays ready (state 3, no cooldown) and adds no Onyx time; each carrier shares
only its copies that count (`shared`).
Checked with `check_artefact_skills_026g.py` (`check_own_cap`, `check_active_cap`); not run in a game.

## Keeper of the Artifacts: an artefact of the match's kind at the match's start (patch 109, unreleased)

The artefact tree's 521 (`../docs/notes/artefact-skills.md`). srp draws one kind a match
(`artefact_carry::keeper`: Larkspur, Onyx, Spring) and writes it into modifier 40 bits 9..11 of
every kit; a joiner taken once the match is in process also gets bit 13 in its kits (late:
`survarium::v026g::keeper::give_late`; one taken in the countdown does not). Every
map has a hidden anomaly (content edit `artefact-keeper-1.json`): no container, energy off, one
empty state, 20 dormant artefacts of each kind. `keeper.register`
(generic_anomaly_core::register_artefacts' entry, 0x31B8E0) keeps the id range of the anomaly with
no container. At each player's tick (`battery.carrier_tick`, base_player::tick before
tick_animations 0x2DAAD3, order 4, after the glow's), a kit with the Keeper bit, once the time
rule is in process (core +18FE4h 3: the countdown's end) and, for a late joiner, once its place
has a death or suicide counted, takes its place's artefact of the drawn kind (place p the p-th of
the kind by id) into its first empty container through the game's own take_artefact; dead, or
with every container held, it waits for a later tick. Once a match: the take marks the artefact
given in its activation time (+2A0h: u32::MAX from its constructor, 0 at the gift, an
activation's time after; read only in state 4, saved in every world in every state), so nothing is
kept outside the world. Once given it is an artefact as any found one: a death keeps it in that
kit's container, and a take with every container held that replaces it leaves it dormant and
still given. Only a Keeper's tick reads the match. The pool's anomaly ticks and saves it, so
nothing is added to a world by the patch. Checked with `check_artefact_keeper_026g.py` (with a
death under flushed denormals and a replacement) and the patch's `gift` tests; not run in a game.

## Courier: a dead kit's artefacts come along to the next kit (patch 109, unreleased)

The artefact tree's 534 (`../docs/notes/artefact-skills.md` "Courier"), modifier 40 bit 14. The
respawn rule's spawn (0x316DA0, every spawn of a match and every replay of its tick) gets two
hooks: `courier.spawn_kits` (0x316DDA, before `mov [eax+0Ch],dl` makes the chosen kit current)
reads the place's entry's +0Ch (the kit it was in) and +0Dh (the kit it spawns in) and keeps a
change of kit for the end of the same call; `courier.spawned` (0x316EAB, the spawn's last pops,
after the new kit's initialise and insert) moves, when the new kit has the bit, each artefact the
death left in the old kit's containers (state 5: the death unlinked its passive) into the new
kit's empty containers, in container order, as many as fit. The old kit's container range is gone
by then (the respawn rule's tick removes the dead player before the spawn, 0x31699B, and its
unload_to_profile clears +168h/+16Ch, 0x2FDBE8), so its artefacts are found in its 23 slots: the
world's registered artefacts (+18940h) whose owner and slot are that slot's, in slot order.
Revision 69 read the cleared range and moved nothing (match 0xf62d810b). The old slot is emptied as
remove_item (0x2FC680) does but without on_removed (vtable+34h), which would unlink the passive a
second time; then the game's own take_artefact (0x2FC850) puts it in and links its passive. A
respawn in the same kit, or one from a kit with no dead artefact, moves nothing. Nothing is added
to a world: a moved artefact's owner and slot are a pickup's. Checked with
`check_artefact_courier_026g.py` (the owner's two runs, the dead kit unloaded by the game's own
unload_to_profile before each spawn, the passive unlinked once and linked once) and the patch's
`artefact_courier` tests; the fix not run in a game.

## A character controller's position stays finite (patch 118, unreleased)

In live match `rec026g_20261106-211841_03439962` (revision 50) a server bot's body went NaN in
one step, around 539 850 ms, after it stood up under a ceiling and walked. It stayed NaN for the
rest of the match in the one game that simulated it, falling ever faster. Its speed, its
`m_last_pos`, its bullets' origins and its animation stream followed (`../docs/notes/snapshot_rules.md`
7.2.1). A 0 ms step is not the cause: the game never steps 0 ms (`tick_events` 0x2D22DE).

**The patch** (the Rust patch `controller_position`, one lohook, `sites_026g.tsv`):
`controller.step_end` (0x7C7D7, bullet_character_controller::player_step's epilogue, which every
path joins). When the controller's position (+0B0h, the ghost object's transform) has an infinity or
a NaN in any float, it is put back to `m_last_pos` (+50h), where the step began, bit for bit. Any
other step is the game's. Nothing reads the position between the step's end and the epilogue, and
the ghost's AABB is next updated from it after the step, so no NaN reaches the broadphase.

A simulation change (`simulation_changes.tsv`'s `next` row). Checked with
`check_controller_position_026g.py` (finite steps byte for byte the original's; NaN and infinities
restored; the original fails) and the patch crate's tests. Not run in a game.

## A kicked game goes back to the lobby (patch 119, unreleased)

The match server kicks a game with 0xFD (`Transport::kick`: repeated invalid inputs, or a game
that restores did not bring back in step, `game.rs`). The game's handler calls
`instant_disconnect(4)` (0x3FDF0A), whose callback `on_match_disconnected` (0x21BE50) calls
`close_current_match(4)` (0x27A790). Its jump table (0x27A958) had for 4 the function's return: the
link was closed by the transport, nothing else was, and the game stayed on its screen (the free
camera, the world) with no match link for good. A lost connection (reason 1) tells the lobby `31`
("back from its match": srp's lobby answers with the lobby state, and the results if the match has
ended) and ends the world (`on_finish_match` 0x1F96F0: the world unloaded, the lobby shown). No
text: the lobby movie shows the lobby as after any match.

**The patch** (`KICK_TO_LOBBY`, one dword, every full build): the table's entry 4 (0x27A968) is
0x27A930, reason 1's `31` and world end, not 0x27A94C, the return. Reason 1's log line before it
(0x27A867) is left out: it names the reason as 1, 5 or else `disconnected_by_initiator`, which
would call a kick the player's own leave. The entry is an address: its relocation stays.

**In state 0 nothing changes.** `close_current_match` returns at once for every reason while the
time rule's state the client keeps (+1F1C60h) is 0 (0x27A7AA): from the connection until the
first tick played after the first world, and again after a close. A kick (or a lost link, a timeout)
on the loading screen or before the first world still leaves the game where it is, as before, and
srp kicks such games too since #1492 (`Removal::NoWorldToJoin`, a late joiner waiting for its first
world; `Removal::NoWorldToResync`, a game back in its match on a new connection): patch 120 ("A match
closed before it played") ends those. A resync keeps the state:
a game kicked there goes back to the lobby as one that timed out there does (reason 0 ends the
world the same way).

Nothing a match computes. Checked with `check_kick_lobby_026g.py` (Unicorn; `../docs/notes/client_patch.md`
section 3.72). Not run in a game.

## A match closed before it played (patch 120, unreleased)

`close_current_match` (0x27A790) returns for every reason while the time rule's state the client
keeps (+1F1C60h) is 0: from the connection until the first tick played after the first world, and
again after a close. So a game kicked (0xFD), timed out, cut off, or left by the menu's
leave_match in the handshake, while its level loads or with its level loaded before its first world
stayed on the loading screen or in the free camera for good. srp removes such games on purpose since
#1492 (`Removal::NoWorldToJoin`, `Removal::NoWorldToResync`, a refused initial world's 0xEA) and #1482
(handshake and refusal caps).

**The patch** (`unplayed_match`, Rust, five lohooks; `../docs/notes/client_patch.md` section 3.74).
The patch keeps one state: a match is open from connect_to_match's connect (0x21C07C) until its first
close, and given up at a logoff (network_client::disconnect 0x27B110). The guard's 0 means "never
played" for an open match and "closed already" otherwise. At close_current_match's guard (0x27A7A4),
for an open match never played:

- **the handshake** (no level asked for: no match core, the world not loading): `31 <order> FF` to the
  lobby, what a lost connection sends; srp's lobby clears the match and answers 0x85 00, which takes
  the match-making panel off the lobby scene. There is no world to end. (A 0xEA cannot come there:
  without a match core the handler skips it, 0x27C6A2.)
- **a level loading** (game_world+4E20h): nothing is ended under the load. The resource queries
  have no cancel, and the game's own abort (on_project_loaded, the lobby's status 0) unloads the level
  but leaves the loading screen up (only lobby_menu::on_deactivate hides it). The close waits: the
  load finishes, on_match_ready shows the world (its 0xDA goes to the closed link, as before), and at
  its end (0x27AEBF) close_current_match runs again for the reason the close came with, past the
  guard. If the lobby says "the lobby" (0x85 00, srp's match over) before the load ends, the abort is
  skipped for an open match the same way (reason 0, the world ended).
- **a level loaded, waiting for its first world** (the match core set): past the guard (0x27A7B0):
  the reason's own close, as a match that played: `31` and the world ended (on_finish_match: unloaded,
  the lobby shown) for a lost link, a kick or an expired message; 0xE0 first for the menu's leave
  (reason 2); the world ended and the results for the 0xEA farewell (3); the world for a timeout (0).

A played match (states 1-3, a resync's) and a closed one go as before (patch 119's path for a kick).
Nothing a match computes. Checked with `check_unplayed_match_026g.py` (Unicorn) and the patch crate's
tests. Not run in a game.

## The game tells what is inside it (patch 125, unreleased)

Each game tells the match server what runs inside it besides Windows' own DLLs, which DLLs
were loaded since its first instruction and which other programs' always-on-top windows
(overlays) are over it. The server only logs it, like the revision byte: no automatic action,
nothing in the db. The rules and the entries are in
`docs/notes/module-report.md`.

**The patch** (`module_report`, Rust; `srp_validate::modules`; `module_watch_026g.asm`):

- **The watch.** The exe's TLS directory (0xA365A8, AddressOfCallBacks at +0Ch: 0x884AA4, an
  empty list, becomes `module_watch_callbacks` in the block `module_watch.data`) names
  `module_watch_tls`, which Windows calls on the main thread before the exe's entry point (and on
  every later thread, which does nothing). The first call registers `module_watch_dll` with ntdll's
  `LdrRegisterDllNotification`. Both are stdcall with three arguments (`ret 0Ch`) and call the
  patch's generated entries (`module_watch.thread`, `module_watch.dll`), which keep the whole
  machine. Kept: each DLL loaded outside the Windows folder (32), with its header's link time
  and checksum read then.
- **The report**, with a match connection's first world (`world_load.loaded`, order 5) and at
  the match's close (`match_recovery.close`, order 2), on patch 126's client-report channel
  (kind 2): the other processes' always-on-top windows over the game's (from `GetTopWindow`
  down the order to the game's window, the one `render_output.present` last presented to: exe
  name from the process list and folder from `QueryFullProcessImageNameW`, class, extended
  styles, the size covered), or why that cannot
  be told; the loader's modules (Toolhelp); the watch's loads; the
  executable allocations that are no listed module (`VirtualQuery`). The game's window is noted
  at `render_output.present` (order 2 after patch 83's). A module and a load tell where the
  file's folder is, a user's name left out. Memory is read only with
  `ReadProcessMemory`.
- **Each minute between** (`game.tick`, order 3, while the match is the connection's live one): a look at
  the windows over the game's alone, told (kind 2, moment `minute <n>`, only those entries) when it
  saw otherwise than the last look; the process list is taken only when some window is over the game.
- **An over window's exe file** (outside the Windows folder): each frame of the match one step,
  the file opened read-only (`CreateFileW`) and asked its size, or its next 8 KiB read and
  hashed, one file at a time; its size and SHA-256 (or `too big`, over 16 MiB by its size and
  then never read, or `unread`) are an entry of the first
  report after its end. The file is never sent. No new hook or engine function.

**The server.** The match server logs each part once per connection, of its own match only, to
`logs/modules.log` (16 files of 4 MB). `release/moderate modules` reads its end and lists each
entry with the accounts that have it, rarest first; `--account <name>` lists one account's.

Nothing a match computes. Checked with `srp-validate`'s tests, the patch crate's tests and
Clippy, the match server's tests and `check_module_report_026g.py` (Unicorn: the watch as
Windows calls it). Run once in a headless Wine game (2026-11-10): it starts, plays and
reports its modules and loads, and an always-on-top window over a windowed game; Windows
not at all.

## Room for the resources helper and render arenas (patch 124, unreleased)

A match load with many decorated players (about 800 camouflage and decal bakes) runs out of two
fixed engine arenas: `out of memory in arena "resources helper allocator"` (8 MiB, 93-96 % used) or
`out of memory in arena "render"` (224 MiB). The rev54 test build, one headless client with 19 bots
wearing live players' gear: 0 of 4 loads got through the stock sizes (2 helper, 2 render); with
`-rh_allocator=32 -render_allocator=320` on the command line 3 of 3 were clean.

**The patch** (`ARENA_DEFAULTS` in `patch_026g.py`, the builds with the late join): the two
defaults, so every way of starting the game (the launcher, the Linux and macOS scripts, a replay)
gets them. One immediate each:

- `memory::preinitialize` (0xE0F20) stores 8 MiB in bytes as the u32 the key's reader
  (`is_set_as_number<u32>` 0x141B0, rh_allocator 0xA80380) writes a value to:
  `mov dword [esp+10h],800000h` at 0xE1099 becomes `2000000h`, 32 MiB. A value given is still MiB,
  `shl eax,14h`.
- `engine_world`'s constructor (0x13660) has 224 in EDI before the reader for render_allocator
  (0xA7C088): `mov edi,0E0h` at 0x13A95 becomes `mov edi,140h`, 320 MiB. A value given is still
  raised to at least 224 (the `cmp edi,0E0h` at 0x13AA7 is kept), then times 1 MiB.

Past these sizes the arena's full allocation still ends the game in out_of_memory_with_crash.
Nothing a match computes; a game with it and one without play together.

**The address space.** The arenas are reserved at the start (memory::allocate_region 0xE1120,
platform::allocate_arenas 0xE9580). The engine sums the fixed arenas and sizes the resource arenas
and its video budget from the address space left; the resource arenas keep their 768 MiB floor
(patch 37). In the test logs the engine's total went from 1 944 846 328 to 2 070 675 448 bytes
(+120 MiB) of the 4 GiB of the large-address-aware process, the resource arenas stayed 512 + 256
MiB, and the video budget (the address space left for the driver) went from 1 848 233 992 to
1 722 507 272 bytes. Nothing else in the exe reads the old sizes: the arenas keep their size from
the registration.

`check_memory_defaults_026g.py <original exe>` (Unicorn 2.1.4) runs both spans, from the key's read to
the registration (0xE108F..0xE10D7, 0x13A81..0x13AF4), with the native `is_set_as_number<u32>` and
a stubbed key reader: absent or not a number, the original's 8 and 224 MiB and the build's 32 and
320; values given (helper 4 to 64, render 100 to 512) the same size in both, 100 raised to 224.
Against the build without it, the default build differs in the four bytes of the two immediates and
the PE checksum. The built exe was not run in a game: the runs above gave the same sizes as options.

## The game tells how much memory it has left (patch 126, unreleased)

The game is a 32-bit process: its address space is cut at the start into fixed arenas and what is
left for the video driver, and a full arena (or a driver without room) ends the game. We sized the
arenas from a handful of crash dumps (patches 36, 37, 78, 124); these reports give the real margins
of players' games. The rules: `../docs/notes/memory-report.md`; the reading: `../docs/notes/client_patch.md`
section 3.76.

**The patch** (`memory_report`, Rust, two lohooks; `vostok::memory`, `srp_validate::memory`). When a
match connection's first world is in (`world_load.loaded`, order 3) and when the match closes on the
game (close_current_match's entry, `match_recovery.close`, order 1, only after a first world), a
snapshot: the address space's free bytes and largest free region (`VirtualQuery`), the engine's video
budget, and every arena of the engine's list with its name, size and use: a doug_lea heap walked
chunk by chunk (used, largest free block), the managed resources' and the multithreaded region's
counts, unknown otherwise. Nothing of the engine's is called: its size queries walk heaps other
threads use without a lock; ours reads only inside each arena, checked readable, and gives up on a
torn walk (a clean one can be slightly stale). The snapshot is written to `srp_patches.log` (a line for the process, one an arena) and
sent in the generic client-report carrier (`srp_validate::report`: 0xE0, prefix
`ff ff ff ff ff ff 03 00`, the match id, the kind, part and parts), all parts at once or none,
through patch 97's one 0xE0 path (`Connection::tell`).

**The server.** The match server logs each part once per connection, of its own match only, to
`logs/memory.log` (16 files of 4 MB): `<name> (account <id>), match <id>, loaded, part 1/2: process
free <bytes> largest <bytes> video <bytes> | arena "render" size <bytes> used <bytes> largest <bytes> | ...`.
`release/moderate memory` lists each arena, tightest first, with its least room left and least largest
free block, and the address space's least largest free region, with who and when. An older server takes
a carrier alone in its datagram for a chunk whose offset is past its total and ignores it, but it
refuses a whole multi datagram that carries one (it cannot measure the carrier): the server ships in
the same release as the patch or earlier. The transport measures the carrier with the codec's own
`srp_validate::report::carrier_len`.

Nothing a match computes. Checked with `srp-validate`'s tests, the patch crate's tests and Clippy, and
the match server's test. Not run in a game.

## Engine threads get 2 MiB stacks (patch 128, unreleased)

Every thread the engine starts had an 8 MiB stack, committed: 57 of them in a 19-bot match on a
24-thread CPU, 456 MiB of the 32-bit process's 4 GiB. The deepest touched 536 KiB, 51 of 56 never
more than 64 KiB (2026-11-09, under Wine, the bake-stress load: map 61, 777 camouflage/decal bakes,
about 5 minutes of play).

**The patch** (`THREAD_STACKS` in `patch_026g.py`, the builds with the late join): one immediate.
`threading::spawn` (0xE3770) gives `spawn_internal` (0xE0930) a fixed size, `mov edx,800000h` at
0xE37BA (file 0xD2BBA), whatever the thread; `spawn_internal` passes it to CreateThread with flags
0. It becomes `mov edx,200000h`. Every engine thread goes through it: splash, sound, network,
logic, hdd, dvd, res_man, res_cook, process termination and the task pool's 2 x min(32, cores)
"task #n" (the count at 0xE425E, the spawn at 0xFC4F1). The game's main thread (1 MiB, the exe's
own reserve) and the threads of the CRT, the driver and Wine are not engine threads.

On Windows the size is committed (no STACK_SIZE_PARAM_IS_A_RESERVATION) and, above the exe's 1 MiB
reserve, is the reserve too: 6 MiB of address space and commit charge freed a thread. 150 MiB with
8 logical CPUs, 342 with 24, 438 with 32.

`platform::allocate_arenas` still counts (threads x 2 + 8) x 8 MiB of stacks into "engine(fixed)"
(0xE98C2..0xE98CB) for its budget (patch 129 makes that term 2 MiB): kept here, so the resource arenas and the video budget are sized
byte for byte as before and the space freed stays free. Lowering that term too would size them
from the real stacks, and would keep a CPU with very many threads (64 and more: 1088 MiB counted
there, without the pool's cap of 32) from failing the "Not enough memory" check at the start
(read in the code, never seen).

**Frames above 2 MiB.** Every frame over 4 KiB calls `_chkstk` (0x429F20) with its size: 1754 of
them, 6 above 256 KiB. `network_client::draw_match_stats` (0x27F780, 5.8 MiB) runs on the logic
thread, from game::tick, only when `-net_stats` is on the command line: with this patch that
option overflows the logic thread's stack. Nothing we ship passes it. The other one above 2 MiB,
`static_render_surface::add_shadow_vertices` (0x16E550, 2.4 MiB), LIKELY never runs: in 0.10b
only `shadow_batched_geometry::build` calls it, and in 0.26g the scene's shadow geometry
(scene+410B6Ch, the one such object) is referenced only by the scene's constructor and
destructor. Neither ran in the measured game (a `_chkstk` touches every page of its frame). The
rest: `on_fs_iterator_materials_ready` (0x1176E0, 560 KiB), three
`scene::gather_streamable_textures` (276-278 KiB), none above 72 KiB after them; the 21 calls whose
size is not a `mov eax` just before take 4 to 40 bytes. The recursion guards in the exe are
Scaleform's (the main thread). Not proven: how deep a chain of calls or a recursion goes on an
engine thread outside the measured game.

Nothing a match computes. `check_memory_defaults_026g.py` runs threading::spawn from 0xE37BA into
spawn_internal to its CreateThread call in both exes: 8 MiB and flags 0 in the original, 2 MiB and
flags 0 in the build. Against the build without it, the default build differs in one byte (file
0xD2BBD, 80h to 20h) and the PE checksum.

Run in the bake-stress rig (2026-11-09, one headless client under Wine/DXVK, 19 bots, map 61,
the build of main with it against the same build with 8 MiB): 52 or 53 stacks of 2 MiB and none of
8 MiB, the deepest touched 540 KiB; the address space in use in the match at most 2757-2773 MiB
against 3085 MiB. Three of four loads clean; the fourth filled the multithreaded arena 17 s after
Play, as one of the two loads with 8 MiB did. Not run on native Windows, nor with a replay, a late
join, the death camera or another map.

## The multithreaded arena: at least 1024 MiB (patch 129, unreleased)

In the bake-stress load (one headless client, 19 bots in live players' gear, map 61, an empty
`streamed_textures`, about 780 bakes) the global multithreaded arena (768 MiB, patch 37) filled 17 s
after Play in 2 of 6 loads, 795 and 800 of 805 MB used, `not enough memory for arena [global mt
allocator]`, with 8 MiB stacks and with 2 MiB ones. The memory profiler (patch 127, not merged) saw
it peak at 760 of 768 MiB in one such load, mostly one 410 MiB transient block from
`query_result::finish_translated_query`. Patch 128 freed about 312 MiB of peak address space; this
patch spends 256 of it on that arena.

**The patch** (`MT_ARENA` in `patch_026g.py`, the builds with the late join): three immediates.

- `memory::preinitialize` (0xE0F20) presets the u32 that `is_set_as_number<u32>` (0x141B0) writes
  the key `mt_allocator` (0xA80150) to: `mov dword [esp+10h],1000000h` at 0xE0FFA. Without the key
  the code added 360 MiB to that preset (patch 37: 752); with it, `shl esi,14h`. The preset
  becomes 400h (1024) and the two branches (0xE100B..0xE1019) one floor: `mov eax,400h` /
  `cmp esi,eax` / `cmovb esi,eax` / `shl esi,14h`. No key or a key that is no number: 1024 MiB; a
  value under 1024: 1024; a larger one: itself.
- `platform::allocate_arenas` (0xE9580) counts (threads x 2 + 8) x 8 MiB of engine-thread stacks
  into "engine(fixed)" (`mov ecx,800000h` at 0xE98C6) before it sizes the resource arenas and the
  video budget from the address space left. The 8 MiB becomes patch 128's `THREAD_STACK_MIB` (2):
  the budget counts the stacks there are. "engine(fixed)" changes by 256 - 6 x (2 x threads + 8)
  MiB: +160 on 4 threads, +112 on 8, +64 on 12, +16 on 16, less from 18 on (-80 on 24). On a
  machine limited by its address space, the budget moves by the opposite (here, 24 threads:
  1643 -> 1723 MiB), and machines with fewer threads start from a budget higher by the same
  amount, so every one stays above 1 GiB. It also takes the start's "Not enough memory" check
  away from very large CPUs (64 threads counted 1088 MiB there).

**Machines limited by RAM** (read in the code, not run). `calculate_desirable_resource_arenas`
(0xE8DC0, 0.10b `memory_win.cpp`) also bounds everything by RAM: the physical memory (0x1B3A1D0)
less the kernel's (0x1B3A200, at least 512 MiB) less "engine(fixed)" must be at least 320 + 768
MiB, or the game stops at its start ("Not enough memory to run Vostok Engine"); the budget is then
at most that less the 768 MiB floor. On fewer than 18 threads "engine(fixed)" grows (above), so
on such a machine the budget drops by the same 160, 112, 64 or 16 MiB, and patch 124 (the same
release) adds 120 MiB on every machine. With the kernel at its 512 MiB floor, the RAM Windows
reports where each line falls, live revision 53 -> with patch 129 -> with patches 124 and 129:

| Threads | Budget under 1 GiB (auto level 3, 0x3CF260 1024 not 2048) | Under 640 MiB (0x3CF260 512) | The start refuses |
|---|---|---|---|
| 4 | 3519 -> 3679 -> 3799 MiB | 3135 -> 3295 -> 3415 MiB | 2815 -> 2975 -> 3095 MiB |
| 8 | 3583 -> 3695 -> 3815 MiB | 3199 -> 3311 -> 3431 MiB | 2879 -> 2991 -> 3111 MiB |
| 16 | 3711 -> 3727 -> 3847 MiB | 3327 -> 3343 -> 3463 MiB | 3007 -> 3023 -> 3143 MiB |

So a "4 GiB" PC that reports about 3.5 to 3.8 GiB, on 16 threads or fewer, can now get the lower
automatic level and the 1024 size where it had the higher; a "3 GiB" PC that reports about 2.8 to
3.1 GiB can now refuse to start where it started. A larger kernel moves each line up by as much.
On 18 or more threads patch 129 lowers the lines (patch 124 still adds its 120). No change here
keeps today's numbers on few threads simply; it is left as it is.

**The one owner of the number** is the exe (`MT_ARENA_MIB`). No launch line passes `-mt_allocator`
any more (the launcher's arguments, the Linux and macOS scripts, `play_skhid.bat`, the updater's
replay, `Skhid-without-updater.bat`, the local clients); they keep
`-minimum_resources_memory_size=768`. A launcher or a script of before still passes
`-mt_allocator=768`, which the floor raises to 1024: a new exe gets 1024 MiB with any launcher, an
old exe (patch 37) 768 MiB with any, as today. A cert-only build (no patch 37 either) gets the
retail 376 MiB without the key; it is no players' build.

**The video budget** (u64 0x1B3A1F8, the startup dump's "video memory stats for engine") is not
reserved: it is the address space the engine leaves for the driver. The render gets it at its
creation (engine_world 0x15574 -> render::world -> render::engine::world 0x117820 -> device+1B0h
and resource_manager+10h) and reads it only against thresholds: above 1 GiB or not (the automatic
level 2 or 3, e.g. 0x1C96E0, 0x190508, 0x19377B, 0x11AB9C), 640 MiB and 1 GiB (512, 1024 or 2048,
0x3CF260), and in the statistics (MiB, 0x13D766). 1643 or 1723 MiB is above both; a machine limited
by RAM can fall under them (above).

Nothing a match computes. `check_memory_defaults_026g.py` runs the key's read to the size stored
in both exes (absent, not a number, 256 to 1536, 2048) and the stack term for 4 to 64 threads
(8 MiB a stack in the original, 2 in the build). The self-test's default-build variant passes.

Run in the bake-stress rig (2026-11-09, under Wine/DXVK, 24 threads, main + this patch): 6 of 6
loads clean, about 5 minutes in the match each; 3 with the launch line without the key, 3 with the
old `-mt_allocator=768`; all 6 logged the arena at 1 073 741 824 bytes, the engine's arenas at
2 339 110 904 bytes (+256 MiB), the resource arenas 512 + 256 MiB, the video budget 1806.5 to
1806.8 MB (1723 MiB, from 1643). The arena's touched extent peaked at 558 to 816 MiB (816 is past
the old arena's end), the address space mapped below 4 GiB at 3001 to 3037 MiB (2757 to 2773 with
768 MiB, 3085 before patch 128). With 1024 MiB a 760 MiB peak has 264 MiB to spare; the 410 MiB
transient needs one hole of its size, so two at once would not fit. Not run on native Windows, nor
with a replay, a late join or another map.

## The memory profiler (patch 127, unreleased)

What fills the engine's fixed arenas (the "render" arena full live on 2026-11-08, "ai" on 2026-10-17)
was known from one dump walked by hand. Patch 127 counts every block of the engine's heaps to its arena
and the place in the game that asked for it. It is the owner's tool, and a worker's when a local test
needs it; players never set its switch: `SKHID_MEMORY_PROFILE=on` in the game's environment (the owner:
`SKHID_MEMORY_PROFILE=on ./Skhid-local.sh launcher`; Windows: `set` it before `Skhid.bat`; run.py passes
it on only when it is started with it).

**Off** (every player's game): the exe keeps the game's bytes where the profiler hooks the allocator. Its
five gates (dlmalloc's `mspace_malloc`, `mspace_realloc`, `mspace_free`, ptmalloc3's two frees of a mapped
block) and its out-of-memory lohook are linked but installed on demand (`install = "on_demand"`,
hooks_026g.py): no instruction more on any allocation or free. What runs: `memory.arenas_ready` once at
the start, and one call per world loaded and per match closing in lohook chains other patches already
have. **On**: at the start (`vostok::memory_profile::start`, checked to run in allocate_region's frame, once,
while only the main thread runs) every site and page is readied, 16.8 MiB of tables reserved with VirtualAlloc,
then the six jumps written (VirtualProtect, the write, the protection back, FlushInstructionCache); a refusal
at any step writes nothing and gives everything back. Snapshots are
written to `srp_memory_profile.txt` in the user data folder when a world is in, when a match closes, before
a full arena ends the game, and at Scroll Lock (polled by the gates); the tables are behind a lock whose
waiters yield after a few spins (`vostok::YieldingLock`). `../scripts/memory-profile/analyze.py`
prints each arena's use, holes and top call sites by live and peak bytes (named from the re-kit) and the
address-space budget. Two owners with no call site worth the name are read from the game's own lists at each
snapshot, nothing called and no lock taken: the resources (managed) allocator's nodes summed by resource class,
and Scaleform's heaps (the Flash UI) by name, with what each holds and uses. Nothing a match computes. Details: `../docs/notes/memory-profile.md`. Checked with
`check_memory_profile_026g.py` (Unicorn) and the patch crate's tests.

## The camera before the start stays out of the walls (patch 132, unreleased)

Before the start the camera orbits the player (patch 31: a drag turns it, the wheel brings it
nearer or further, 1.5 to 4.6 m). The game places it without looking at the level
(update_inverted_view 0x2422B0), so at many spawns of many maps it was inside a wall, or on the far
side of a thin one, and the player saw the wall's inside or the room behind it. The lobby's camera
has always had a ray for this (0x2844D0); the match's orbit had none.

**The patch** (the Rust patch `camera_walls`, one lohook, `sites_026g.tsv` `camera.viewed`, first of its handlers): after
update_camera's view update (0x1F3650), in the orbit modes only (not the first person, not a
spectator), a ray goes from the pivot (the player's place raised 1.4 m) toward the eye with the
lobby camera's filter (the level's collision that bullets hit). Its hit gives the pull the eye
wants: in from the orbit to 0.2 m in front of the hit (the near plane is 0.05 m), at the pivot when
the wall is nearer than that. The eye is never shown behind that wall: a pull short of what it
needs is made up at once (only eased in, the eye was behind it for a few frames: the owner,
2026-11-23). So that this seldom has to happen, the pull starts early and goes in smoothly: while
the orbit turns, a second ray goes where its way will be 0.3 s on at the turn since the last frame
(31 degrees off at most), and the pull that wall would need is wanted already, approached by
1 - e^(-10 t) of the way in t s (95 % in 0.3 s). Back out the pull goes by 1 - e^(-3 t) (in 1 s),
so that a ray leaving a bar or a branch of the detailed meshes does not throw the eye out again
(the owner, 2026-11-09). A new orbit (the warmup's first frame) starts at the pull it needs. The
pull is taken from the
wheel's distance, which is kept, so the wheel moves the eye at once as before. Nothing in the way:
the game's view, untouched. Nothing a match computes. `../docs/notes/client_patch.md` section 3.103
has the evidence.

The spawn's view is out of the body (revision 72's could start inside it: a player tucked in a
corner saw the inside of his model, the owner, 2026-11-23). A new orbit (the warmup's first frame)
whose way has less than 0.75 m of room (0.69d's third-person camera's rule, its tick 0x2002AE3B0: the
same pivot, ray and 0.2 m margin) is turned about the level's up by the least 5-degree steps to one
side or the other whose way has it (the owner: "camera can move a bit to the side"); where none has
it, the way with the most room. The turn goes into the orbit's own yaw (the handler's +34Ch, which
process_warmup_mode adds the drag to), so from the next frame the game's orbit is there and the
first drag goes on from it, with nothing to hand over. After that the movement is the game's own:
the drag's yaw and pitch, the wheel's distance, and only the pull above, with no nearest (by a wall
close behind the eye may come into the body). Revision 73 kept every view 0.75 m out by holding the
view shown the frame before where the way had less room: the drag did nothing until the way had the
room again (held up to 56 frames on end by a wall 0.5 m behind, 172 in a corner, for ever in a box;
the owner, 2026-11-27: "the camera now gets stuck"; then "let's have the original logic for moving
camera when player has controls (walls are not passed through though)", "it is just spawn camera
position should not be inside character"). Rays a frame: one or two; a spawn with no room up to 71
more, once.

Checked: `check_camera_walls_026g.py` runs update_camera from its start in both exes, a frame a
call (the game's own orbit code; ray_test planes or nothing, the performance counter a clock of
its own): no wall, the original's view and registers bit for bit, one ray; a new orbit with a wall
1.3 m or more out, the eye at once in front of it with the original's turn and yaw; a spawn with a
wall 0.6 m out across the way, in a corner (walls 0.3 m behind and to the left), with walls 0.3 m
behind and to both sides or in a box 1.5 m wide, its yaw turned 55, 75, 150 and 35 degrees, the view
the original's at that yaw with the eye 0.75 m out or more in front of the walls, in a cupboard 0.8 m
wide the way with the most room; the next frame the same view, the first drag the original's turn on
from there; an orbit going on turning to a way 0.5 m from a wall, the player's turn and the eye at
once 0.3 m out; a wall that comes in an orbit, the eye in front of it at once; one that goes, the eye
out by the rate above, and the original's view again once the wall has gone; a turning orbit, the
second ray where the way will be, and a wall only it meets pulling the eye in by the rate above; the
drag round and round from the spawn's yaw (3 degrees a frame twice, 1 back once) by a wall, in a
corner, a dead end, a box, under a ceiling and in a cupboard, the turn and the eye's way the
original's at every frame, the eye in front of every wall; the first person, a spectator and a player
without a physics world, the original's. Run in a game (the owner, 2026-11-23: eased in, "almost good", the
eye briefly behind a wall; the ray ahead since).
## Texture streaming's bookkeeping in Rust (patch 137, unreleased)

Two functions the render thread runs every frame took about 8 % of it in the profiles of the owner's live
revision-54 game: scene::update_streaming_data rewrites the record of every object drawn with a streamable
texture from the object's proxy through four virtual calls (the texel factor with three x87 square roots),
and resource_manager::get_texture_video_memory_size sums the registry's texture memory for the renderer's
statistics, searching every texture's name for "$user$" a byte at a time. The more textures our content
loads, the more both cost.

**The patch** (`texture_streaming`, Rust, two lohooks, each the whole function, leaving by its `ret`;
`vostok::streaming`). The records are walked in the game's order; each proxy is read once by its vtable
(the exe's three classes: a model surface, a decal, a grass patch) and the record made by the classes'
methods ported, one square root for a surface. The registry is walked as the game's map iterator walks
it, each name searched 16 bytes at a time (SSE2). Every value written is the game's bit for bit, the x87's
NaN rules included. Nothing a match computes.

Checked with `check_texture_streaming_026g.py` (Unicorn: both functions on made-up scenes and registries
in both exes, every byte the same) and the patch crate's tests (the search against strstr, the x87 model
against this CPU's x87). In a match's size: update_streaming_data 74 % of the instructions and 56 to 75 %
of the cycles, get_texture_video_memory_size 48 % of the instructions and 34 to 68 % of the cycles
(`../docs/notes/client_patch.md` section 3.79): about 2 to 4 % of the render thread. Not run in a game.

**Only when read** (2026-11-28). Both functions now do their work only on the frames that read it:

- update_streaming_data only on a frame that launches the streaming worker, whose update_wanted_mips is
  the records' one reader: process_streaming launches it only when no streamed texture is in flight
  (scene +1CA164h) and none is loaded and waiting (+210170h), and else returns before any record is
  read. A record is written from its proxy alone, so the launch frame's update writes what it wrote
  before; the surface's streaming mark the update clears is read only by the proxy's slot 18h, which
  nothing calls. The worker gets the same records at every launch: the same textures stream, at the
  same frames.
- get_texture_video_memory_size only while r_show_detailed_statistics draws the render statistics, its
  value's one reader; else 0. While the statistics show, the same value; in the first 16 frames after
  they are turned on their average (and for 32 their least) still holds the zeros of before.
- the texture pools' two sums (2026-12-12) only while the same statistics are drawn. After that sum
  renderer::render calls texture_storage::occupied_memory and total_allocated_memory (0x13D8AF,
  0x13D8EE), each a walk of every slot of every texture pool, for the lines "texture pool used" and
  "texture pool total". A fourth lohook (`streaming.pool_statistics`, 0x13D8A8, before the game's own
  test of the pools) gives that test no pools while the statistics are not drawn, so the game passes
  both sums as it does without pools; the two lines stay at the 0 each frame's start gives them. With
  the statistics drawn, the same sums; after they are turned on, the same 16 and 32 frames as above.

In the rev75 replay of a 16-player match the worker launches on 79 to 85 % of the frames; the two functions
took 11.9 % of the render thread before, 7.9 % after.

**The pending removal by the record's copy** (2026-11-28). process_pending_remove_texture_instances walks
every record of every streamable texture for each removed object, loading each record's proxy for its
owner; a third lohook (`streaming.pending_remove`, 0x155A2C) runs that walk in Rust by the record's own
copy of the owner (+8, always the proxy's: only the proxy's constructor writes it, before its records
exist), in the native's order, and leaves to the native's freeing of the proxy. The same records leave the
same lists onto the pool in the same order; no proxy read. Checked with the same script (the whole
function in both exes, every byte the same). In the replay the function took 0.44 to 0.58 % of the render
thread before, 0.04 to 0.10 % after.

## Streamed textures one mip ahead (patch 327, unreleased)

The owner, 2026-12-09, at Distance detail Maximum: while walking "different things load" and "mip
flickers". Maximum keeps models at LOD0, but a streamed texture's resident mips still follow the
camera: the streaming worker asks each texture for the mips its nearest instance's screen size needs
(0x1C8640: a size estimated from the instance's bound sphere, then a power of two), with no margin,
and the mip comes frames later. In a walk at 2 m/s through the owner's spot 1 on map 500, 2 to 10 %
of the picture (vines, a door frame, a sign on the floor still a brown smear) was blurrier than with
every mip loaded, each part sharpening in one frame when its mip arrived; at rest the stock picture
is the full one.

**The patch** (`STREAMING_MIP_AHEAD`, four bytes): the `- 1` of the wanted mips (`subss xmm1,xmm2` at
0x1C8942) is gone, so every instance asks for one mip more than before, clamped as before to the
texture's own mips and to 5. A mip is loaded before the screen needs it, so its arrival changes
nothing that is seen. In the same walk the blurred share summed over 50 poses went from 100 % of a
picture to 4 % (a 51st pose, the first step, is left out: its stock frame was a long one and shows
the step's motion blur). Nothing a match computes.

**Cost** (the texture pool read from outside the game every 100 ms, the same walk held 2.5 s a pose):
the table's slots (932 MiB at quality offset 0) are made at the start whatever is used; of them 305 MiB
were in use at the most stock and 446 MiB with the patch, and patch 182 made 22 MiB of slots more
(none stock; its budget is 256 MiB). With every streamed texture at its full size 737 MiB were in use
and 164 MiB made. The slots
are device textures; the game's address space was not measured (a load reads one mip more through
the resources allocator, for its time).

Checked: the exe built (`tools/test-build`), captures (`docs/notes/client_patch.md` 3.137). Not
played; not run on Windows.

## Shader constants: a faster copy, no upload of unchanged bytes (patch 134, unreleased)

The perf profile of a live rev54 game (the owner's, shooting) had shader_constant_buffer::set_memory
(0x11B5A0) at 11.65 % of the main thread, the most of any function (5.2 % without shooting), and
d3d11.dll (DXVK) at 7.7 %. Before each draw the backend's constant tables copy every bound constant
into their buffers' shadows (constants_handler::assign 0x3D6300/0x3D6640/0x3D6830, a bone palette
from skeleton_render_model_instance::set_constants 0x15A520, 70 call sites), then update
(0x3DDFD0, from update_buffers 0x3D63F0) maps every buffer whose m_changed (+64h) is set with
WRITE_DISCARD, copies its whole shadow (+58h, +5Ch bytes) and unmaps it. Two costs:

- set_memory copies one byte at a time with a compare (about 10 instructions a byte: 11081 for a
  1 KiB bone palette);
- it sets m_changed always (0.10b's source set it only when a byte differed: `m_changed |= diff >
  0`; 0.26g compiles to `mov byte [ebp+64h],1`), so every bound buffer is uploaded before every
  draw, also when its bytes are the ones on the GPU (a skinned surface's palette, the same for its
  depth pass, its colour pass and each shadow cascade; the frame's view constants).

The patch (`constant_upload_026g.asm`, four `code` hooks of the Rust patch constant_upload):

- set_memory, the whole function: the same copy 16 bytes at a time (SSE2, unaligned), the original's
  loop for a tail under 16; the registers left as the original leaves them (EAX = ECX the end, DL
  the XOR of the first differing byte pair or 0, EDX's upper bytes, EBX, ESI, EDI, EBP; XMM0 and
  XMM1, which it uses, saved and restored), m_changed set as before. The 67 copies of set_memory
  the compiler inlined elsewhere are left as they are.
- the constructor (0x3DDFA1, 0x3DDFAC): the shadow's block is 2 x size + 16 bytes, all zeros: the
  shadow, the upload's state (a dword: 0 never uploaded, 1 uploaded) and 12 bytes, then a copy of
  the shadow as last uploaded. Both ways a buffer is made (resource_manager 0x3BFEEC, a temporary
  on the stack, and 0x3BFFCF) go through it, and no other code stores a malloc_impl block at
  +58h (0x3DDFB3 is the only one); the destructor frees the block as before.
- update's start: with m_changed set it compares the shadow with the copy, copying it as it goes;
  when the buffer was uploaded before and no byte differs it clears m_changed, as the upload does,
  and returns; else the original's Map, copy and Unmap (0x3DDFDD). The test is of the bytes, not
  of m_changed, so a shadow written by an inlined copy is uploaded as before.

The GPU's bytes are the original's at every draw: a buffer is a dynamic one (usage 2, CPU write)
and update is the only code that writes it (every Map of the exe read: 0x3DDFFA is the only one of
a constant buffer; a dynamic buffer takes no UpdateSubresource); skipping a WRITE_DISCARD whose
bytes are the ones mapped last leaves the same bytes bound. Not equivalent only for a source that
overlaps the shadow less than 16 bytes ahead (the copy goes 16 at a time); no caller passes one
(the sources are the constants' own values).

Measured in `check_constant_upload_026g.py` (instructions in Unicorn): set_memory 593 -> 97 for
64 bytes, 1801 -> 202 for 192, 11081 -> 924 for 1 KiB, 33935 -> 2661 for 4 KiB; a made-up run of
150 draws over four buffers (a view matrix a frame, a world matrix each draw, a bone palette new
half the draws, material constants rarely new) 2.14 M -> 0.48 M instructions and 600 -> 268 Maps.
In the game: set_memory's 11.65 % is expected to fall to about 1 %; the Maps saved (and DXVK's work
for each, on the main thread and its CS thread) depend on the scene and are not measured yet.

Nothing a match computes (rendering only). Checked: `check_constant_upload_026g.py`, the self-test's
test_writes, test_call_shapes, test_rust_hooks and test_rust_code on the default build. **Not run in
a game.**

AVX2 variants (patch 293's dispatch): `constant_upload_set_memory_avx2` and
`constant_upload_update_avx2` compare and copy 32 bytes a step, then one 16-byte step, then the
baselines' own byte tails (the same bytes written, the same DL, EDX, EAX, ECX left, VZEROUPPER before
the game's code; a source overlapping the shadow less than 32 bytes ahead would differ, and none
does). `check_simd_variants_026g.py` (native, Ryzen 9 5900X): 200000 cases each, 0 differ; about
105 -> 77 cycles a set_memory and 445 -> 395 an update (random buffers of 16 B to 4 KiB, its copy
still `rep movsb`).

## A draw's matrices without stalls (patch 237, unreleased)

Before every draw renderer_context::set_w (0x149D10) takes the object's world matrix and makes
the matrices the shaders read: m_wv = m_w * m_v (multiply_affine 0xEE700), m_wvp = mul4x4(m_wv,
m_p) (0xEEA10), m_wv_inverted_transposed (try_invert 0xEE040, in place), and the transposes of
m_w, m_wv and m_wvp, then sets four vertex and three pixel constants. Each product went into a
stack temporary and was copied into the context with `rep movs` (six 64-byte copies), and each
transpose (0x58B70) wrote a row as four 4-byte stores to the stack and read it back as two 8-byte
loads: a store forward that fails, eight a call, four calls a draw. In the replay of live match 4424
(16 players, rev75's content) set_w was 4.7 % of the render thread's CPU and transpose 1.7 %.

The patch (`matrix_setup_026g.asm`, two `code` hooks of the Rust patch matrix_setup):

- transpose, the whole function: a row gathered from the source's column into four registers, then
  written; all of a row's reads before its writes, as the original's, so a result over its source
  comes out the same. XMM0 is left as the original leaves it (the last 8 bytes written, its upper
  half 0), every other register kept.
- set_w up to its constant sets: m_w copied with four 16-byte moves, the three products written
  straight into the context's fields by the game's own functions (through the engine library), the
  four transposes as SSE shuffles (bits moved, no arithmetic), then the original's constant sets and
  epilogue at 0x149E08 with its frame.

The same bytes: the products are the game's functions on the same inputs, a transpose moves bits;
the context's fields, the constant buffers' shadows and EAX, ECX, EDX, EBX, ESI, EDI, EBP and ESP
are the original's after set_w (XMM0..7 differ, but multiply_affine
and mul4x4 use all eight, so no caller keeps one across set_w). m_w is copied whole before it is
written, which differs from `rep movs` only for a source over m_w less than 64 bytes off; the
callers pass an instance's transform or a matrix of their own.

Measured in `check_matrix_setup_026g.py` (instructions in Unicorn): transpose 55 -> 43 a call (its
stalls are the cost, not its instructions), set_w 2832 -> 1268. In the replay (match 4424, the same
window): transpose and set_w 2.6 to 3.0 % of the render thread's CPU before (0.41 to 0.58 ms a
frame), 0.5 % after (0.07 ms).

Nothing a match computes (rendering only). Checked: `check_matrix_setup_026g.py` (`tools/check
matrix-setup`). **Not run in a game** but the replay.
## The animation's math, faster and the same (patch 136, unreleased)

The simulation thread spent about 6 % of its time in three x87 instructions (fsin, fcos, fpatan:
about 100 cycles each) and 3 % in a knot search with a division per try, all of it the animation's:
every frame each bone of each animation turns its Euler angles into a quaternion (a sine and a
cosine of each half angle) and a weighted one goes through an axis and an angle (profile of the
live game, 2026-11-09).

- **Sines, cosines, atan2** (`animation_math.rs`, `vostok/trig.rs`): Rust `call` hooks on the nine
  calls in quaternion::quaternion (0xED2E0, 0x74290) and get_axis_and_angle (0x74300), each of which
  stores the result as a float at once. A double-precision kernel (fdlibm's) gives that float when it
  is provably the one the x87's result rounds to (|x| <= 64; not near a zero of a reduced argument;
  not within 2^-34 of a midpoint between two floats), and the game's own function otherwise (0.1 %
  of the floats up to 64). Every float of sin and cos and 2.4 billion atan2 pairs match this CPU's
  x87 bit for bit (`cargo test -- --ignored`). About 9 ns a call instead of 25.
- **The knot search** (`animation_math_026g.asm`, a code hook at time_channel::domain 0x3B3340): the
  same tries in the same order, (current + i) mod n, counted up instead of divided. From a current
  under n the tries up to the last knot but one are made four at a time (both ordered compares in
  SSE lanes, the first lane that holds is the first try that does), reading only the channel's
  knots. computed_local_bone_transform passes a current of 0 for every channel of every bone of
  every animation, so the search walks each channel's knots from its first.

- **Two-knot channels.** At 0x3B31A0, evaluate_frame can select interval zero directly if the
  current is zero and the two knots are ordered. The clamp puts every time in this interval.
  The game's own cubic still uses the original time, including for extrapolation. Other
  channels take the existing search. In three captured replays 171 of 233 samples in the domain
  search were processing two-knot channels (the saved ESI matched a captured clip's channel).
  A native 32-bit run over all bones of 59 captured clips at 45 timestamps took a median 288
  TSC ticks per bone before and 219 after on a Ryzen 9 5900X, nine passes each. This times
  the nine-channel evaluator, including its input setup and output checksum.

The framework learnt an `f32` argument and result for `call` hooks (returned in ST0, as C and the
game's x87 functions return it) and engine rows called directly with an ST0 result.

Every float the game computes is the same: nothing a match computes changes, no row in
`simulation_changes.tsv`. Checked with `check_animation_math_026g.py` (Unicorn: the game's own
functions in both exes, 0 of 62000 cases differ) and the crate's tests. Not run in a game.

## The sign-in's password through srp's own cipher (patch 139, unreleased)

`../docs/notes/sign-in-cipher.md` says what is sent and why. The game's sign-in code stays as it is:
after the server's "user name valid" byte it starts its stream's handshake, writes the password
message and reads the answer through OpenSSL, and the patch answers OpenSSL's calls.

**The patch** (the Rust patch `sign_in_cipher`, five lohooks, `sites_026g.tsv`):

- `sign_in.cipher_begin` (0x380504, on_user_name_answer_received for the answer 0Bh, before the
  handshake's start 0x38B840): a sign-in's cipher begins, whatever an abandoned one left.
- `openssl.connect`, `openssl.read`, `openssl.write` (SSL_connect 0x4D4C60, SSL_read 0x4D4CA0,
  SSL_write 0x4D4D70, after `push ebp / mov ebp,esp`; the exit is the function's own
  `pop ebp / ret`): answered by `sign_in_cipher::game`'s machine over the SSL's BIOs (BIO_read
  0x44C630, BIO_write 0x44C740): the hello and the wait for the server's, a sealed record, the
  opened record. Only asio's engine (do_connect 0x38B6D0, do_read 0x37FAB0, do_write 0x37FAE0)
  and OpenSSL's unused bio_ssl.c call them.
- `openssl.get_error` (SSL_get_error 0x4D6E30): what the last call left: 0 done, 2 more of the
  server's bytes wanted (engine::perform 0x37F940 reads the socket and calls again), 1 failed. A
  failure queues an error (ERR_put_error 0x44A270): perform takes ERR_get_error's code for it, and
  a code of 0 would be a success to boost.

The game's one-time key comes from OpenSSL's generator (ssleay_rand_bytes 0x46B6E0), as the TLS
handshake's secrets did. The server's side is `../servers/login-server/src/sealed.rs`; a game
without the patch and a server with it (or the reverse) cannot sign in, which the release's minimum
patch revision keeps from happening. Nothing a match computes. Checked with `cargo test` and clippy
(patches, sign-in-cipher, login-server, srp) and `check_sign_in_cipher_026g.py`. Played 2026-11-10: two
games under Wine signed in to a server on another machine and played a match; no Windows game yet.

## A replay shows every player (patch 135, unreleased)

Watching a replay, the minimap and the Tab map showed the followed player's team and only the
enemies that team had spotted, and over the heads only that team's markers and names: as in the
match. A replay is watched after the match, so it shows every enemy: its dot, red, and over its head
the marker teammates have, red, with its name in red while left Alt is held
(`../docs/notes/replay-map.md`). In a replay the local player is the one the camera is on.

- `update_minimap_players` (0x239420) lists a place's dot when its player is in the world, alive,
  and on the local team or spotted (+348h above 0); at the spotted test (0x239505,
  `cmp dword [eax+348h],esi`) a replay goes on to the listing (0x23951B).
- `render_name` (0x1F2AD0) places a player's marker on the same rule (0x1F2B3D..0x1F2B62) and, while
  left Alt is held, shows its name (0x1F2DCD), coloured by `set_player_icon_color` (0x23C0C0): an
  enemy 0xFF0000 (0x1F300F). At its spotted test (0x1F2B50, `cmp dword [esi+348h],0`) a replay goes
  on (0x1F2B5D).
- The player icons movie never shows an enemy's marker (`HUDIconLayer.canShow`, the list
  `initialize_match` sends as `root.set_enemy_icon_ids`). Before that send (0x235709, ESI the ui;
  the late join's `lists_hook` is on the bytes after it, 0x23572B), before any marker of the
  match, the movie is told `root.srp_show_enemies(replay)`; while true it shows enemies' markers,
  whatever list it is given (the list is sent again at 0x236915).
- The hud movie's Tab map names an enemy (`PlayerRed`) in red, in every match (Alt, patch 82).

**Never in a match.** The patch keeps no state that says "a replay": each hook asks the game's
own network client (the player's or the hud's game world +9Ch, +53ACh) for its class, by its vtable
(`vostok::world::Playback`). Only a `.sur` replay's client is a `replay_network_client` (0x9FF344, its
one constructor 0x218A40, called from 0x1EBF60); a live match's, and a live spectator's, is the
`network_client` (0x9FFB14, 0x219E7C), and then every hook leaves the game's test as it is (no client:
the same). Taking this path in a live game means giving its network client another class, which ends
its match: no easier than changing the game's own `ja`. Nothing a match computes. Checked with
`check_replay_map_026g.py` (Unicorn: each site in the original and the patched exe, a teammate and
an enemy spotted or not, no local player; a live match, no client and a replay, by the client's
vtable; the icons movie told or absent),
the patch crate's tests, and the movies' Ruffle harnesses (`ReplayEnemiesHarness.as`,
`TabMapNamesHarness.as`). Not run in a game.

## A replay's keys (patch 140, unreleased)

A replay had no keys of its own: its player (the movie `replay_player.swf`) is the mouse's, and a
followed player who left the match and came back was not followed again
(`../docs/notes/replay-keys.md`).

- `game_world::on_keyboard_action` (0x25CD00) gets every key before the player's handler. At its
  start, after the Tab cursor's hook, a key that goes down while the game plays a replay is kept:
  the arrows, A, D, the comma, the full stop, Space, F1 to F3.
- `game_world::tick` after the simulation's move (0x1F7C3C, every frame, a paused one too): the
  replay player movie (`[[ui+14h]+108h]+4`, the ui the game world's +1FCh) is told the kept key,
  `root.srp_key(name)`, and does with it what its buttons do. Not at the key: the movie's
  `update_position` seeks at once (0x233E2F calls the seek 0x1EE2E0), and the frame's replay
  reading (0x1EDEF0) still has the clock from before the keys, so a seek back was followed by a
  reading on to the old time and the world stood still, ahead of the clock.
- At the same place the movie is told the places in the match (the core's `active_places`,
  +18FD8h), `root.srp_places` with a bool a place, when they are others than that movie was last
  told. `select_player` (0x233EBD) follows a place only while it is in the match
  (`get_active_player` 0x26D6A0), so the movie asks again for the followed player's place that
  came in.

Nothing a match computes, and nothing in a live match: both hooks ask the game's network client for
its class (`vostok::world::Playback`) and do nothing without the replay client. Checked with the patch
crate's tests (the key mapping) and in a game (2026-11-11, the owner's replay of match 0x1fe297e3:
the keys, the merged list, 29 seeks without the history error). No Unicorn check.


## Distance detail option

Graphics now includes a **Distance detail** arrow picker: **Normal**, **High**,
or **Maximum**. High extends model/material/grass LOD ranges by 1.5× and
grass distance from 100 to 150 metres. Maximum selects static model LOD0, material
LOD0 and grass LOD0. Normal preserves the existing adaptive behavior, including
the FOV correction. Apply, Cancel and persistence use the native integer
option and bounded `r_distance_detail` command: 0 Normal (default), 1 High,
2 Maximum. Textures stream the same in all three (next paragraph).
Hardware mip filtering, frustum and occlusion culling remain active. Maximum
also removes grass's separate 100-metre cutoff and forces the draw-time grass
model selector to LOD0; changing only the culling cache did not affect that
selector. The sun's shadows follow it: Maximum keeps every model caster in
every cascade (no per-cascade screen-factor cull), draws grass shadows at the
camera's grass LOD (not one coarser) and at every distance (not 25 m);
High lowers the cull thresholds by 2/3 and draws grass shadows to 37.5 m;
Normal is unchanged (`docs/notes/client_patch.md`, "Sun shadows").
Model shadows already took the camera's LOD. The cascades' edges were hard; with patch 341 and the pack
`sun-shadow` a cascade's rim is mixed with the next cascade (`docs/notes/renderer-026g.md` 4.6).
The Graphics presets include this row: Ultra selects Maximum; High selects High;
Minimum, Low and Medium select Normal. Changing this row away from the selected
preset selects Custom through the native integer-option comparison. The
option uses the same native integer option and preset loops as the other
quality rows; Flash only places the stock arrow picker.

Maximum does not turn texture streaming off and does not keep full texture mip
chains, as this section said before (corrected 2026-11-12; found by reading the
exe, not by a run; `docs/notes/client_patch.md`, "Textures in Maximum"). The
command replaces `r_use_texture_streaming` and still writes that command's byte
(options+132h: 0 in Maximum), but each of the byte's ten readers tests
device+1BCh first and reads it only when that is set. device+1BCh is
`engine_world::command_line_editor`'s answer (0x13DA0: the byte at 0x225FD56),
and nothing in the image writes that byte: it is 0 in the game, so the switch is
the editor's and in the game textures stream in Maximum exactly as in Normal.
The one texture hook (`detail_texture`, 0x3D9C43) is reached only for a texture
record that is not streamed, where it drops the resource manager's mip cut from
the request; streamed textures never pass it.

The screenshot's hospital model switches LOD1 → LOD0 when the view turns
5.4° at the same player position. Executing the original selector with the
released hospital asset reproduces that switch; maximum detail selects LOD0
at both views. The model has 20,194 triangles at LOD1 and 50,496 at LOD0.
These mesh counts measure geometry cost, not FPS or GPU memory.
See `../scripts/distance-detail/reproduction.txt` for inputs and assumptions.

Validation: `check_detail_026g.py` executes native model/material/grass/texture
paths and menu Apply/Cancel in Unicorn; `selftest_026g.py::test_detail` checks
hook bytes, targets, relocations and counts. The engine-call library and FOV
checks pass. `../scripts/distance-detail/check.sh` checks all ten translated
labels, both arrow buttons, Apply/Cancel state and tab revisits in CPU Ruffle,
replaying callbacks captured by the native check (its third argument is the
`native-check.json` report). The manifest
content build contains only main_menu and the six localization tables.
Implemented and tested in emulation. Played: the two-choice (Normal/Maximum)
native menu and the grass correction, by the owner in the local game under Wine
on map 247 (2026-11-12, before High was added). High has not been confirmed in
a game; save/restart and FPS/RAM/VRAM costs still need a running-client check.
Not released.

Run the combined native and menu regression with `tools/check distance-detail`.


## Graphics rows: Lighting and Shaders (patch 344, unreleased)

The owner (2026-12-10), from the options audit (`../docs/notes/graphics-options.md`): "Drop Lighting
'Ultra', which is identical to High"; the Shaders row "merge to Low and High, with High using Ultra's
cut-off". `patch_026g.py`'s `GRAPHICS_CHOICE_COUNTS`, `SHADING_SHADOW_CULL`, `GRAPHICS_DATA` and
`OPTION_INDEX_CLAMP`:

- Lighting offers Low, Medium, High (the count pushed at 0x262A79, 4 -> 3). No reader tells
  `r_lighting_quality` 3 from 2: `options::use_ssr` (0x3CD460) compares `>= 2` and the shader macro
  (`render_cc_u32::fill_macro` 0x3CD320) is 3 for 1, 2 and 3.
- Shaders offers Low and High (0x262AB7, 4 -> 2; the list's second label `st_options_high`, 0xA74358).
  `r_shading_quality`'s readers tell only 0 from the rest: the shader LOD (0x158D2C, 0x177417, and
  `r_use_shader_lods` only there), the G-buffer's culls (0x17757A, 0x177ADE), the pre-rain pass
  (0x17CB1B) and the macro (1, 2, 3 -> 3: the water's program and every material's) - but for the sun's
  caster cull in `stage_shadow_direct::prepare_visibile_objects` (0x175218): the cascade's screen
  threshold times 0.85, 0.75 or 0.5 for 1, 2 or 3 (1.0 at 0). Its two branches for 1 and 2 jump to 3's
  0.5 (0x175239, 0x17523E): every value above Low keeps Ultra's casters. Distance detail (patch 19's
  hooks around it, unchanged): Maximum skips the cull (0x175212), so there the values were already equal;
  High scales the threshold by 2/3 after the factor (0x17528E); Normal uses it as it is.
- Presets (0xA702B8): Ultra's Lighting 3 -> 2; High's and Ultra's Shaders 2 and 3 -> 1 (High). Minimum,
  Low (0) and Medium (1, the stock default row) are unchanged. "Default settings" asks every row for its
  last choice, which the list's own clamp makes High.
- A saved old value: the command keeps it (the same picture as High, above); the list shows it as its
  last choice. `options_item_int::initialize` (0x261130) takes the command's value as the index no
  further than the item's count - 1 (+1Ch), where it stored its low byte; the preset comparison
  (0x261310) then sees the index the list shows. The monitor list (the same initialize) has a count of
  0 until it lists the monitors: no limit then. (Since patch 348 the arena's `option_initialize` does this.)
- What the merge changes in the picture: a player on Shaders Medium or High (stored 1 or 2) gets Ultra's
  caster cull, more small sun-shadow casters in each cascade at Distance detail Normal and High (none at
  Maximum). Not measured: no counter of the casters drawn was read.

## Texture filtering: 16x or 8x (patch 348, unreleased)

The owner (2026-12-10): "16x default and ability to switch to 8x". `register_samplers` (0x157730) made
`s_anisotropic`, the sampler of the world's textures, with MaxAnisotropy 8 as a constant
(`mov dword [esp+30h],8` at 0x1577BA), and nothing read `r_max_anisotropic` (options+CCh, 0..16, the stock
default 4: "16x" of the stock list). `anisotropy_026g.asm` (block `anisotropy.code`, about 120 bytes of
code, no data), `patch_026g.py`'s `ANISOTROPY_HOOKS` and `ANISOTROPY_LIST`:

- `anisotropy_sampler` (0x1577BA): MaxAnisotropy 16 from a value of 4 and above, 8 below. `s_base`,
  `s_linear` and `s_detail` are not anisotropic and stay so.
- When it applies: `register_samplers` runs at the renderer's start and again at an options change whose
  reasons hold 20h (`engine_world::end_render_options_changing`, 0x118185..0x11818E: `test bl,20h` /
  `call 0x157730`), the reason `r_max_anisotropic` is registered with (0x3CE93D). So Apply changes it at
  once (read in the code; not run in the game).
- The list shows two choices, 8x and 16x: the count pushed at 0x26289F is 2, and the labels the stock
  table's last two (the push at 0x2628A1 names 0xA742F4 + 0Ch, an address in the image under its
  relocation as before). Its index counts from 3: `option_initialize` (all of
  `options_item_int::initialize`, 0x261130) gives a value of 0..3 (the stock Off, 2x, 4x, 8x: the 8x every
  player drew) index 0 and 4 and above index 1; `option_apply_value` (in `options_item_int::apply`,
  0x2612AA) writes index + 3. Every other list's index is as patch 344 made it (the value, no further than
  the list's last choice). The item is told by its command's name (cc+10h, the string 0xA06588 its
  registration and the menu share).
- A saved value: the stock default 4 (and a hand-written 16) shows and draws 16x; a saved Off, 2x, 4x or 8x
  (picked when the row did nothing; the owner's own is Off) shows and draws 8x, the picture it had. The
  presets and Default settings never set this row (their ids are 9..19).

## Replay file errors (patch 141, unreleased)

A replay file that cannot be opened now shows **Couldn't open replay**, the
attempted path, and instructions to check the file and replace an example
command-line path with the real path in quotes. Closing the message exits only
that replay process with code 1, without the native assertion/crash dialog.

The Rust `replay_file` hooks change only the replay reader's open options and
result handling. Successful opens use the original native file handle. The
shared file-system function is unchanged. `check_replay_file_026g.py` exercises
the original reader and Windows open code, with OS operations stubbed.
See `docs/notes/client_patch.md`, "Replay file-open errors", for evidence and
current integration limits. No release revision is changed or reserved.

## The grass sort's distance (patch 146, unreleased)

A rare crash in a match's first seconds (rev58: read of 0x50 at 0x162085, in the grass culling)
was the stock game's own: `grass_world::process_culling` sorts the visible grass patches by
distance to the camera, and one of the sort's comparator copies (0x1603B0) added the three
squared terms in another order than the others. At a one-ulp tie the sort's insertion trusted the
first and walked past the array's start. `GRASS_SORT_ORDER` swaps that copy's two adds (8 bytes at
0x160430), so every copy computes the same distance. `check_grass_sort_026g.py` runs the game's
`__linear_insert` on such a pair: the original reads before the array at 0x162085, the patched exe
sorts it (needs Unicorn). See `docs/notes/client_patch.md`, "The grass sort's distance".

## The game shares in the lobby (patch 150, unreleased)

The original game was made to share its files by BitTorrent while a player sits on the login
screen or in the lobby, never in a match (we share there too, below): its updater started as Windows' "Survarium Update
Service" with the word `seed`, talking to the game over a named pipe. It never ran (the game
looked for a registry key under a garbled name and gave up). Now the game's own setting
`enable_torrent_seeding` (user.cfg, "Allow torrent": the launcher's box writes it) decides, off by
default (`LOBBY_SEEDING_DEFAULT`: the original's was on), and the game's own triggers do it:
`switch_to_login` and `switch_to_lobby` start it while it is on, a replay never does. The
original's `switch_to_game_world` stopped it (the pipe closed: the updater ends); the owner
(2026-11-18) wants it in matches too, so that function's jump over its stop, a replay's, is taken
always (`MATCH_SEEDING_KEEP`, 0x1ED184: `jz` to `jmp`), and the one updater shares until the game ends. The Rust patch `lobby_seeding`
(`rust/patches/src/lobby_seeding.rs`, sites `seeding.*`) names the pipe
`\\.\pipe\skhid_seed-<process id>` and starts `updater_skhid.exe seed <pipe>` beside the exe
(CreateProcessW, no window) where the game asked for the service. Its options stay hidden. The
game writes every setting into user.cfg at its end, so a player who played before this patch has
`enable_torrent_seeding on` there (the old default): the default alone does not turn it off for
them. The updater's
side (the 1 MB/s cap, the stats ticks) is `client/updater/README.md`; the rules
`docs/notes/torrent-downloads.md`, "Sharing from the game". `check_lobby_seeding_026g.py` runs
`start_seeding_impl`, `switch_to_lobby`, `switch_to_login`, `switch_to_game_world` and the command's callback in both
exes (needs Unicorn). See `docs/notes/client_patch.md`, "The game shares in the lobby". Not run
in a game.

## Empty shots are not logged (patch 148, unreleased)

Match 0x30ffba2c (FFA Saloon, rev59) logged 85 engine asserts `m_bullets_in_queue > 0`, 61 of them
in 2.4 s, about 25 ms each. `weapon_core_fire_state_base::on_shot_event` (0x30EBF0) fires nothing
for a `shoot` mark that comes with its fire state's queue spent, and asserts first. A semi-automatic
fire state a quick second press refilled restarts its clip at each input change, and the Colt
Python's mark at frame 2 is then crossed again (`docs/notes/fire-queue-assert.md`: replays of the
match). `EMPTY_SHOT_QUIET` makes the assert's own skip (0x30EC1F, taken when its counter runs out)
always taken, to the function's return: the original's empty shot, without the report. Shots,
queues, animations and sounds are unchanged. `check_empty_shot_026g.py` runs the function in both
exes (needs Unicorn).

## The console command `collision` (patch 156, unreleased)

`collision` in the console draws the level's collision geometry near the camera as lines, a colour
a filter group, and prints a line a group with its count in the world (the owner, 2026-11-16;
`../docs/notes/collision-view.md`, `../docs/notes/client_patch.md` section 3.112). Only static
objects of the map's groups 2, 8 and 0Ah: a player's hit model (40h) and controller (824h), a
battery and a grenade are never drawn. A mesh's triangles near the eye come from its own BVH
(btBvhTriangleMeshShape::processAllTriangles, a callback of ours), boxes, spheres, capsules and
cylinders are outlined as they stand, a compound's parts where they sit; within 20 m, 10 m or 5 m,
the first that stays under 65536 lines (2 MiB, VirtualAlloc'd the first time the view is turned on).
`collision walk`, `shot` and `solid` show what stops walking, bullets and the camera, or both;
the anomalies' damage zones are drawn too (`collision anomaly` alone), red while on, dim red while off. The lines are made in mt_draw after the simulation
(`camera.viewed`) and drawn on the render thread's next frame through system_renderer::draw_lines
among the game's own depth-tested debug lines (`render.debug_lines`, 0x13D9C1). Nothing a match
computes changes. `check_collision_view_026g.py` runs the command, update_camera over a made-up
physics world and the render site in both exes. Not run in a game.

## Ctrl+V in the console (patch 157, unreleased)

Ctrl+V (and Shift+Insert, the same binding) pastes the clipboard's text at the caret of the
console's line, as typed (the owner, 2026-11-17; `../docs/notes/console-paste.md`,
`../docs/notes/client_patch.md` section 3.83). The engine's text edit already binds both keys to
`ui_text_edit::paste_from_clipboard` (0x3482C0), a stub that only logged "not implemented"; a lohook
at its start (`console_paste.paste`) pastes and returns. The first line alone (a control character
or a line separator ends it), its printable ASCII characters, cut to the line's max length (255)
with the line kept; a selection is deleted first, as a typed character's. One set_text: one
text-changed event and one undo step. No text on the clipboard: nothing. Nothing a match computes
changes. `check_console_paste_026g.py` (`tools/check console-paste`) makes a text edit with the
game's own code and takes every key through its bindings in both exes. Not run in a game.

## The first-person eye stays out of surfaces (patch 158, unreleased)

The view no longer shows the inside of a log or a ceiling when crouched under it (the owner,
2026-11-17; `../docs/notes/head-clearance.md`, `../docs/notes/client_patch.md` section 3.84).
Crouched, the eye is 1.06 m up in a 1.1 m capsule, and the near plane (0.05 m) went through what
the capsule touched; objects with shot but no walker collision let the capsule in. A lohook at
update_camera's eye (`camera.eye`, after the ragdoll's) casts one ray from 0.4 m under the eye to
0.12 m past it against the level's shot collision and puts the view's eye 0.12 m short of a hit at
once, easing back when it clears. The ray goes through leaves (the game materials foliage_coniferous,
foliage_deciduous and foliage_dry): the vine bushes are shot collision a walker goes into, and the
eye dropped up to 0.4 m in them, the hands jumping up the screen (the owner, 2026-11-18). The view alone: the shots, the hit models and the movement are
the game's. `check_head_clearance_026g.py` (`tools/check head-clearance`) runs update_camera in
both exes. Not run in a game.

## The aimed view is aligned to the gun's idle pose (patch 172, unreleased)

A shot shows in sights and scopes as in 0.45a6 (the owner, 2026-11-18 and 2026-11-20;
`../docs/notes/aim-pose.md`, `../docs/notes/client_patch.md` section 3.92). At full aim the game
makes the gun's `aim` locator the camera from the bones of the frame, so a gun whose `aim` hangs
on the bone its fire clip kicks (ten ported guns, on `offset`) showed no kick. A lohook in
process_hands_ik before calculate_aim_alignment (`hands_ik.aim_alignment`) moves the weapon's aim
locator into the gun's model at the idle pose (locator x bone, on no bone) the first aimed frame
the idle clip alone poses the gun, and again on each later one; the game's own alignment then reads
that, as 0.45a6 reads the idle pose it keeps from a weapon's creation. At rest nothing moves. Drawing only: the recoil, the
shot and the worlds are the game's. `check_aim_pose_026g.py` (`tools/check aim-pose`) runs the
site through the game's own alignment in both exes. Not run in a game on Windows.

## Scrolling the console (patch 159, unreleased)

The console's output scrolls (the owner, 2026-11-17; `../docs/notes/console-scroll.md`,
`../docs/notes/client_patch.md` section 3.85): the mouse wheel three lines a notch, Page Up and Page
Down a page (the shown lines less one), End (Ctrl+End too) and Enter back to the newest line, as does
opening the console. Scrolled up, the view stays where it is while new lines come in; down to the
newest line, it follows them again. The history is every line of the run: the console has always
drawn the game's log file (`<application>_<user>.log`) through the engine's scroll view, whose
"follow the last line" flag the stock console never cleared. Three lohooks before the stock code
(`console.key` 0x1EAA0, `console.wheel` 0x1C810, `console.activate` 0x1C760) set or clear that flag
and move the view's pad; the console still takes every key and wheel turn before the game's handlers.
Nothing a match computes changes. `check_console_scroll_026g.py` (`tools/check console-scroll`) runs
the three functions on the game's own scroll view in both exes. Not run in a game.

## The ported 0.21 maps render the 0.21 way (patch 130, unreleased)

The owner (2026-11-09): exact 0.21 rain on the ported 0.21 maps (Vostok Radar Station v0.21,
`v021d_level_03`), our render patched for those maps only, the native maps unchanged. The falling
rain already runs 0.21's code in 0.26g; the patch makes the rest 0.21's, with the content pack's
0.21 shaders and textures (`../docs/notes/client_patch.md` section 3.82):

- **Wet surfaces**: on a 0.21 map's scene stage_pre_rain's wet pass draws with 0.21's pixel shader
  (`wet_surface_v021d.ps`), at any shading quality (0.26g skips it at 0).
- **Rain drops**: rain_drops_parameters1.zw are 0.21's half floats, and the drop texture is 0.21's
  (`textures/ported/v021d/engine/rain_drop`).
- **Grass**: a material with `srp_grass_v021d` in its effect config draws its grass with 0.21's
  vertex shaders (the seven `vertex_base*_v021d.vs` families): 0.21's sway.
- **Water**: a forward water material with `srp_water_v021d` takes 0.21's 1024^2 wave normals
  (`textures/ported/v021d/engine/water_waves2`).
- **God rays**: on a 0.21 map's scene they are drawn once a frame, by the geometry's atmosphere
  stage, as 0.21 draws them; 0.26g draws the whole pass for the sky's stage as well, so the sky got
  the rays twice (the pale, blown-out glow facing a low evening sun).

A map is a 0.21 one when its project's config root says `srp_renderer_v021d: true`; it is its own
scene that is drawn the 0.21 way (the lobby's scene, drawn while the match's project is loaded, stays
native), until its project is removed. The two rain effects compile 0.21 twins of their techniques
after their own, on every map, and the stages pick a twin only on that scene.

**The patch** (the Rust patch `v021d_render`, `rust/patches/src/v021d_render.rs`; fourteen lohooks, three
of them on the project sites the lamps share): `wet_surface.compiled`, `wet_surface.begin_pass`, `rain.compiled`,
`rain.drop_texture` (the twins), `pre_rain.wet_gate`, `pre_rain.wet_apply`, `rain.drop_scales`,
`rain.drops_apply` (the draws), `atmosphere.god_rays` (the rays), `material.begin_pass` (grass), `water.normal_texture` (water),
`project.insert`, `project.removed`, `project.destroy` (the map). Nothing a match computes. Checked
with `check_rain_v021d_026g.py` (with the 0.21d exe, 0.21d's own drop parameters bit for bit) and the
patch crate's tests. Not run in a game. It needs the content pack's files and keys in the same
release.

## Face choice (patch 123, unreleased)

0.26g draws every character with one head, `gameplay/bodyparts/default`'s `body_parts.head`. With
srp's faces (`../docs/notes/face-choice.md`) the data lists `body_parts.heads`, each face with a
`data`, `data_helmet` and `data_mask` model, and srp gives each account a face.

**The patch** (`faces`, Rust, eight lohooks; `../docs/notes/client_patch.md` section 3.87):

- what srp says of the faces is kept a table per thing: the account's own (srp's byte after `0x87`)
  and its squad members' (after `0x88`, the one told longest ago making room) by name, and each
  place's of the match or replay shown (srp's block entry 5 after the options; no entry, every face
  0) from its options' read until its scene is left (game_world::on_deactivate). A profile that is
  a place of those options is drawn by them; any other, the lobby's own and squad characters, by
  the lobby's. A late joiner's place gets its face from srp's block after its proposal's profile
  (`SRPX 05 01 <face>`), read at the dispatch after patch 114's check and then taken off the
  message for the late join's code;
- profile_skin_visual_cook's head (0x205662, only reached when no item's `remove_head_model` took it)
  is the face's: its mask variant under a mask, else its helmet variant under a helmet, else its
  `data`; a missing variant its `data`; a face the data lacks face 0; its `additional_models` (hair)
  records of the head; the skin's name gets `f<face>_` for a face but 0, so two players in the same
  gear with other faces are other skins. Without `heads` the native head, as today;
- a worn helmet's or mask's entry (0x204B36, where the cook has chosen the key it reads the item's
  models from) is the face's own, `data_head_<face>`, when the item's config has it (0.69d0's
  `models.head_<n>`), else its `data` as today; the face the head's, and `f<face>_` in the skin's
  name for it too (once).

The lobby's characters, a match's and a replay's players alike. Nothing a match computes. Checked
with `check_faces_026g.py` (Unicorn) and the patch crate's tests. Not run in a game.

## The render's geometry pools (patch 164, unreleased)

The render keeps every static vertex and index buffer in two pools of D3D11 buffers it makes at its
start: vertices 22 chunks of 4 MiB, indices 20 of 1 MiB (video memory, taken from the texture
pool's budget). A buffer the pool has no room for is its own D3D11 buffer, logged "No enough memory
in vertices pool": drawn the same, one driver allocation a buffer
(`../docs/notes/client_patch.md` section 3.88).

Each character skin makes every part's mesh again (skeleton_combined_model_cook), so two skins with
the same torso hold two copies of it. Faces make more skins (two players in the same gear with other
faces are two), and in a 10 v 10 with faces the vertex pool was full at the match's load.

**The patch** (`geometry_share`, Rust, three lohooks): a pooled buffer of 8 KiB or more with the same
bytes, stride and pool as a live one takes that one's range; a range stays in its chunk while a
buffer holds it. A table of 2048 ranges in the arena (96 KiB); the pools' sizes are the game's.
Nothing a match computes. The memory profile (patch 127) tells both pools and the sharing in each
snapshot. Checked with `check_geometry_share_026g.py` (Unicorn) and the patch crate's tests; run in
the faces memory test (section 3.88).
## A weapon's fitted modules: scope frame, eye, left hand, shells (patch 161, unreleased)

The client's side of the attachment system (`../docs/notes/attachments.md`, "Stage 2"): a weapon
config names its gun and what is fitted to it (`data/srp_gun`, `srp_scope`, `srp_muzzle`,
`srp_grip`), the `weapon-modules` crate's `resolve` says where everything stands, and the patch
writes the game's own records after the game filled them: the scope's and the eye's locator records
after `load_weapon` (0x24B0E1), the left hand's records after `weapon::activate` filled them
(0x244649), its finger sets there and at each change of view (0x298664); the shell effect keeps the
frame the scope had (0x2443EE). `rust/patches/src/attachments.rs` over `vostok::attachments`.

The table (`resources/gameplay/weapon_modules.srpm`) comes in with the items dictionary's configs
(0x2C8963, 0x2C8AA0); the weapon cook asks for the bare body and each part's model (0x24AAB4,
0x24AC30, 0x24ACF0) and `weapon::draw` puts the parts in the scene (0x245017; out at 0x245353,
0x244017, 0x24B190). A weapon's scope item is the one `data/srp_scope` names, in place of
`addons/rifle_scope_dict_id` (the cook 0x24AA15, its callback 0x24AD13). A gun that lies alone
(a dropped one, a dead body's) gets its parts with its body. The site table and the reasons are
in the note, "The client's runtime".

With it, two numbers of `configs::create_binary_config_buffer` (0x358AA8, 0x358ABC;
`ITEM_CONFIG_ARENAS`): the stack arena an upgraded item's config is rebuilt in is 64 KB, not 16.
Its allocator has no bound, each fitted module adds an entry to the gun's config, and six guns'
configs were within 5 entries of what 16 KB holds.

Linked; `check_attachments_026g.py` (`tools/check attachments`) runs
every site in the build and the original. Nothing a match computes changes by the patch alone.
## A part of a tick moves a body at rest (patch 166, unreleased)
The world steps to the time of each precise input inside a tick, and the character controller ran its
step for a part of a tick only when the body had moved in its step before: a body at rest took none of
its player's keys until a whole tick. In a fight, or through a burst of precise inputs, players stood
still with their keys held, in every game alike. `STEP_PARTS` (0x7B76B, one branch of
`bullet_character_controller::updateAction`) runs `player_step` for every step; it moves a body by
dt / 0.05 of the tick's step and returns at once for one with nothing to do, so a part moves a body by
its own share and nobody goes faster. A simulation change. The rule and the numbers:
`docs/notes/fall_damage.md`, "A part of a tick moves a body at rest"; the code: `client_patch.md`
section 3.89. Checked with `check_step_parts_026g.py` (Unicorn; `tools/check step-parts`). Not run in
a game.
section 3.89. Checked with `check_step_parts_026g.py` (Unicorn; `tools/check step-parts`), and in a
game on revision 68 (a scripted walker, ticks cut and uncut: the figures are on PR #2325).

## No white hit marker through walls (patch 167, unreleased)

A hit through a wall gives the shooter no white hit marker; glass, foliage, cloth and paper (armor 0)
do not count, and a kill through a
wall shows exactly what "Kill marker only" shows (the owner, 2026-11-21; the rules:
`../docs/notes/hit-marker-walls.md`, the code: `../docs/notes/client_patch.md` section 3.90). A round
that goes through a level's surface of armor above 0 (the material's +4Ch, try_pierce's A) is noted
when try_pierce lets it through; its hit
on a player marks the shooter's collector walled, unless a clear hit of his is still to be drawn;
draw_damage_collector takes its copy and skips its invoke while the collector shows a walled hit. The
kill marker is the kill event's own call, unchanged. The hud alone: nothing a match computes or a world
holds changes. Checked with `check_hit_marker_walls_026g.py` (Unicorn; `tools/check hit-marker-walls`)
and the hud's Ruffle harness (`../scripts/hud-options/check.sh`, HudHarness). Not run in a game.
## The technical tree (patch 180, unreleased)
The fourth skills tab (`../docs/notes/technical-skills.md`). Every skill travels packed in kit
modifier 47 (`spot_enemy_traps`, read by nothing of 0.26g), parsed once by the `technical-skills`
crate, which srp shares. Rust modules `technical_skills` and its siblings (`technical_*.toml`).
- Tank Pocket / Tank Depth (413/414): at apply_kit_parameter's epilogue (`medical.pocket_count`,
  order 1, before the medical tree's clamp) a kit whose worn slots hold an oxygen tank (item config
  `data.type` 1) gets a pocket or a pocket size a rank (2 at most). srp's kit layout counts the same.
- Steady Breath (403) at `technical.breath_vibration` (0x31D95B) and `technical.dispersion`
  (0x2E1DBE), Deep Breaths (431) at `medical.sprint` (order 2), while the player's oxygen tank
  (vtable 0xA1C874) is on.
- Oxygen Rush (442, Last Gasp until 2026-11-22): `technical.tank_spent` (0x33E661, ECX the air
  left, EAX the ms the tick spent) counts the tank's use without a break (`technical_skills::TankUse`,
  +292h u16, 0 again when switched on at `technical.tank_switch` 0x33E403 and at both refills) and
  starts the boost after every 20 s of it and when the tank runs out (one start when both): stamina
  full, the boost's end in the tank's tail padding +294h (a running one's end moved to now + 20 s),
  both saved after m_amount_ms: `technical.tank_save` / `tank_load` (6 bytes: a world-format
  change), cleared by `tank_construct` and both refills; x1.1 at `medical.movement` (order 2); its
  end at `battery.carrier_tick` (order 6). srp-validate's `OxygenTank` reads both.
- The tank's own player modifiers (an oxygen pack's weight limit and energy cost rolls): a node
  of each of its 68 floats (+108h) that is not 0, made at `technical.tank_construct`, linked into
  its holder's current kit as `booster::add_modifiers` links a booster's at `technical.tank_refill`
  (vtable +38h, a spawn) and `technical.tank_load` (a world load), its room freed at
  `technical.tank_unmade` (0x33E2C0, ~oxygen_tank's entry). The game links none for a tank, so the
  lobby's limit counted them and no match did (`technical-skills.md`, "The tank's own modifiers").
  A simulation change.
- Dexterous Hands (401) at `technical.battery_take` (0x338B61) and `technical.resupply_time`
  (0x2F8147, the ms passed at an ammo crate), Sapper (411) at `technical.defuse_time`
  (0x304F92), Rearm (433) at `technical.trap_shot` (0x305552, exit to its `ret 28h`) and
  `technical.trap_reopen` (0x304DCF, exit past the delayed action; engine rows
  `engine_trap_switch_state` 0x305210 and `engine_trap_insert_collision` 0x304E20).
- Trophy Trap (423): srp sends a skilled player's trap pocket one unit more; refills never fill
  it (`technical.resupply`, 0x2FFD1B); a disarmed enemy trap does (`technical.trap_defused`,
  0x304FCF).
- Blast Drill (404) at `medical.hit` (order 2), Scavenger (443) at `player.killed_event` (order 2,
  its frame: time, killer, source).
- Bear Trap (444) at `medical.wound` (0x32A28B, order 2; the site's ESI is the hit): a leg's pool
  hit by a trap set of a skilled holder is stored as 0.
- Toxic Smoke's and Bear Trap's 1.5-unit grenades and traps are srp's (`KitLayout::share`) and the lobby's
  (`PlayerInfo.pocketUnits`); nothing of them in the exe.
- Sharp Ears (412, `technical_sharp_ears`): at `weapon_sound.made` (order 2) an enemy's pin pull also
  plays a long-range copy of its sound (content edit technical-sharp-ears-1) through
  game_world::play_sound 0x25B940 for a local player with the skill; presentation only.
- Return to Sender (422, `technical_return_to_sender`): patch 85's Use press on a live enemy grenade
  is sent as a command (marker bit 29, all six quick bits; srp checks the skill); every game at
  `technical.throw_back` (0x2D8747) removes the grenade from the physics world and throws it along
  the player's view. Composed in artefact_carry's input end and hud.
- Dead Man's Switch (432, `technical_dead_man`): a dead player's profile input 80h (sent on the
  50 ms grid, `game.frame_end`; the throw key at `technical.game_key`) drops one of its smokes at its
  body at the place's tick (`technical.place_tick`, 0x321790).
- Dense Smoke and Toxic Smoke (402, 441, `technical_smoke`): the client grenade grows to 270h bytes;
  a skilled thrower's smoke keeps a toxic cloud (saved: current_state bit 3 and 16 bytes) that hits
  enemies inside each tick, drawn green (pack toxic-smoke); its particle instance paused for
  rank x 2.9 s of its hold. Forest Protection (patch 109's modifier 41) takes a toxic cloud for a
  damage zone: `smoke.anomaly_zones` (0x332833, exit 0x33283C) for the hit's factor, patch 111's glow
  by `effect::Player::in_toxic_smoke`.
Changes what a match computes (simulation_changes.tsv `next`); the tank saves 4 bytes more.
Checked with `check_technical_skills_026g.py` and `check_technical_smoke_026g.py` (Unicorn) and the crates' and servers' tests; not run in a game.

## A part of a tick: its least walk and the speed read from it (patch 168, unreleased)

With patch 166 every part of a tick is stepped, but a part still differed from a whole tick in two
places. A part asked a walk under 3.2 mm (1 ms of a walk, 1 or 2 ms of a slow walk) was skipped as a
body with nothing to do: the original stood still until a whole tick, patch 166 lost that part's ground.
And a player's measured speed, which a jump reads as it begins (its forward speed and its animation),
was the last step's: a part of a tick reads the speed ramp further on than its tick, so a jump begun in
a cut tick flew faster. The Rust patch `tick_parts` asks the least walk's test of a part what its tick
would be asked at the part's pace, and lets only the step that ends a tick write the measured speed.
Whole ticks are the original's bit for bit. A simulation change. The rule and the numbers:
`docs/notes/fall_damage.md`, "A part of a tick: its least walk and the speed read from it"; the code:
`client_patch.md` section 3.93. Checked with `check_step_parts_026g.py` (Unicorn; `tools/check
step-parts`) and in a game (revision 68 with patches 166 and 168, a scripted walker, cut against uncut).
## The forward effects of 0.44a5 (patch 169, unreleased)
The transparent effects of the ported Londons (0.32a4's and 0.44a5's: blowing sand, fires, the sky's
clouds) draw as their donors draw them, not as blank quads (the owner, 2026-11-21: "we do proper
conversion completely"). 0.44a5's forward_default and particle_lighting compiles read three switches
0.26g's do not, each a bit of the shader configuration that picks the programs: `use_ttransparency_dxt1`
(the transparency map is a DXT1 image: CONFIG_USE_OLTA), `use_uv_tiling` (the maps tile by
`constant_tile_uv`'s four factors: CONFIG_USE_DISPLACEMENT) and `apply_distortion_to_emissive_only`
(CONFIG_USE_FUZZINESS). The patch sets the same bits from the same fields at both compiles' call of
compile_begin, sends `constant_tile_uv` as 0.44a5 packs it, and binds `probe_diffuse_mult` (the batch's
probe's diffuse multiplier times the environment's probe intensity), which 0.44a5's particle lighting
programs read (`../docs/notes/client_patch.md` section
3.91; `use_uv_scrolling` is patch 28's). The programs and the masks that read the two new macros come
with content pack `forward-effects` (resource-porter `build-shader-macro-pack`): players' forward and
particle lighting programs under their wider keys, and 0.44a5's (byte for byte 0.32a4's) for the keys
players lack. No material players have today sets any of the three fields, so their effects compile as
before. Rendering only: nothing a match computes or a world holds changes. Checked with
`check_forward_effects_026g.py` (Unicorn; `tools/check forward-effects`). Not run in a game.
## Freeze Tag (patch 160, unreleased)

Two teams, best of nine: first to five round wins. A lethal hit freezes the
player in place, skipping normal death/ragdoll teardown. A living teammate
within 2 metres and across a clear line of sight thaws them after 4 continuous
seconds; a frozen body thaws by itself after 120 s (no credit). A team's last one
fighting is on the other team's minimap and Tab map. A team wipe scores a round; the round ends and
the next one starts as Artifact Hunt's, by the same code (the rules' `artefact_hunt_rule::Restart`,
the exe's `round_countdown::respawn_tick`): 3 s of play, the 1 s fade whose end respawns everyone
through the native team spawn path, the 5 s countdown at the spawns (the match start's: the warmup
camera, patch 31's kits, a switch a life); the match point ends the match after its 3 s. No artifact
rescue in this first version.

Mode 12, initially on Rudnya day (`freeze-tag-1.json`). The stock team score
bars, collection progress widget and blocked-hit sound provide the feedback.
A frozen player's name is drawn ice blue in the player icons movie (his own
colour back on thaw; `tools/check freeze-names`), and each game draws the
frozen glow `fx/artifacts/human_frozen` (pack freeze-tag-glow: the Spring
activation glow in ice blue, fainter) on his body as scene particles from the
world's state, never in the simulation, on his skeleton (his hit model and model, as
the effects' presenter plays a living player's glow, 0x2AC290), shrinking to 15 % of its size as a
teammate thaws him (`game_world.after_move`, order 6, and `game_world.deactivate`, order 4).
The shared world parser owns the versioned round state, including scores,
frozen places and progress. See [the rules and native lifecycle](../docs/notes/freeze-tag.md).
`tools/check freeze-native` exercises the installed hooks, HUD calls and
rollback. Frozen players reuse the native pre-match orbit and wheel zoom;
thaw restores their previous camera. Two sites are shared with Artifact Hunt and patch 78, chained by order:
`respawn.tick` (0x316826: a frozen or lethal body's death respawn is void,
then Artifact Hunt's path: the countdown's kit switches, what falls due in the
3 s and the fade held, the fade's end making every place due at once) and `carry.input` (0x2D86E0: a held body's input leaves
through the function's `ret 8` before patch 78 sees it). An actual local match
remains pending.
## Artifact Hunt, mode 13 (patch 171, unreleased)

0.46c2's Artifact Hunt (two teams, one artefact, rounds, sudden death) as a rule of the game's own: the
rules are `crates/artefact-hunt-rule`, the game's side the Rust module `rust/patches/src/artefact_hunt.rs`
(`artefact_hunt.toml`, `src/vostok/artefact_hunt.rs`). A cook of class 481 registered after the game's
own (`game.query_base_resources`), our copies of the client tdm cook's and tdm_rule_core's vtables, the
rule's tick in the world's second list; the respawn rule's death delay (the waves) and its tick (a round's
restart holds the places due, its end spawns everyone); patch 78's `carry.input` asks the hunt first (the
frozen countdown applies no input, exit `held`; the use key's take and delivery; the Drop key); patch 109's
getter sites add the carrier's two modifiers (lists 4 and 2); `hunt.can_sprint` refuses the carrier; his
minimap dot for both teams, his icon mark (0x1F2D8B, the marker only his teammates see), and his glow
(`artefact_wood_shine`); the
artefact's model and its idle, spawn and destroy particles in the world (a query of the patch's own, the
scene reconciled each frame); the announcer's seven lines (sound collections in the game's language's voice);
the hud's `root.artefact_hunt_update` (30 Numbers), its messages, the prompt and the welcome. The spec and design: `docs/notes/artefact_hunt.md`; the code: `client_patch.md`
"Artifact Hunt (patch 171)". Slots 8 and 9 read the place as the low byte of the dword the game's roster loop
gives them (0x2D2180: its upper bytes a pointer's; taken whole through revision 74, no leave reached the rule and a
carrier who left and came back had the artefact at his base): a carrier who leaves drops it where he stood, as at a
death (`client_patch.md` "The place of slots 8 and 9"). A simulation change for mode 13 only. Checked with
`check_artefact_hunt_026g.py` (Unicorn; `tools/check artefact-hunt-native`) and `cargo test -p
artefact-hunt-rule`. Not run in a game.
## The engine's log without the lines that tell nothing (patch 174, unreleased)

The game's log, and the console that shows it (the console draws that file), no longer get the engine's
lines that tell a player or a bug report nothing (the owner, 2026-11-21: "what about console having
million garbage lines?", "and logs I think too?"). A lohook at logging::log_message's start
(`logging.message`, 0x111ED0: the one writer of every engine line, on any thread) knows a line by its
format, the exe's own string at every caller, and returns at once (its `ret`, 0x111F73) for these:
"Unknown Client status received" (every 98 and 9B: the lobby menu's default for messages it has no work
for, `../docs/notes/lobby.md`), the renderer's list of every display mode ("  %dx%d", some twenty a
start), "atmosphere recalculated (...)" (each scene and weather change), "QOS_CONTROLLER ENABLED"
(each connection), "Console command [..] not found for options_item" (the stock options no variable
backs, eight a start), "<file>, new id = N" (an error for a baked texture loaded from its folder: patch
70's cache hit) and "cook of '' [quid N][class 107] failed" (the camouflage baker's query of a type it
bakes nothing for, with no name, one or two a baked surface; any other failed cook is written). Every
other line is written as before; nothing a match computes changes. The engine's own filter
(`logging_rule <channel> <verbosity>`, user.cfg) takes a whole channel at a level, and these share
theirs with lines that matter. `../docs/notes/client_patch.md` section 3.95. Not run in a game.

Scaleform's missing glyph (2026-11-29, a player's report: the console filled with it in a match) is
written once: "Missing \"<font>\" glyph '<c>' (0x<code>) in \"<field>\"" (with the font's ranges and
its search, five console lines) comes at every layout of a text whose font has not a letter of it, so
every frame for a teammate's name over his head while the marker moves and scales (a name may hold
any letter; Scaleform's own once-a-text flag, DocView +107h bit 10h at 0x61B832, does not outlast a
layout). scaleform_log_output's lines are known by their file (".\engine_scaleform_initialize.cpp",
0x9DBF60), the message is the first argument of their "%s"; a missing glyph's first line (the font,
the letter and the field) is written the first time, then not while it is among the last 256 written
(their CRC-32s). The fonts themselves have every letter our texts and names need
(`../flash/*/glyphs.tsv`, `tools/actionscript/README.md` "Fonts"). Not run in a game.

## Armour penetration does not fall with distance (patch 173, unreleased)

A bullet's damage falls with distance by its weapon's and round's own falloff (min_damage_amount x
k_min_damage_amount between their damage distances); its armour penetration fell with it, by the same
fraction, in `update_bullet_position` (0x32EE90). The owner, 2026-11-21: "make it so that penetration
doesn't fall with distance". `PIERCE_DISTANCE` (0x32F174, the store of the piercing after the falloff,
a five-byte nop) keeps the bullet's penetration where the muzzle, walls and ricochets left it; damage
falls as before. Penetration also decides which walls a bullet gets through, so a far bullet goes
through what a near one does. A simulation change. The code: `../docs/notes/client_patch.md` section
3.94. Checked with `check_pierce_distance_026g.py` (Unicorn; `tools/check pierce-distance`). Not run in
a game.

## Every wall costs a bullet something (patch 175, unreleased)

A wall of armour A let a bullet of piercing P through with its damage, piercing and speed x k, k = 1 -
(1 - clamp((P - A) / A, 0, 1))^2: 1 from P = 2A on, so with patch 173 (piercing kept at every range) a
strong round went through brick (0.20) and concrete (0.23) for nothing at any distance. The owner,
2026-11-21: a bit more wall cost; of the rules weighed, the softer. `PIERCE_WALLS` (try_pierce
0x32D960, 49 bytes in place at 0x32D99E) makes it k = 1 - q^3 (2 - q), q = A / P (1 - q^2 until the owner, 2026-12-02,
found walls too punishing: brick kept 56 / 81 / 94 %, concrete 41 / 75 / 93 %; this is above the square and never above
the original at any P / A): A = 0 still lets a bullet through
whole, P <= A still stops it, which walls a bullet gets through is unchanged, a body hit is untouched.
Brick at P 0.3 / 0.46 / 0.84 keeps 60 / 87 / 98 % (the original 75 / 100 / 100 %), concrete 44 / 81 / 96 %
(the original 52 / 100 / 100 %). A simulation change. The damage calculator and the weapon card's Pierces
percent follow it. The code: `../docs/notes/client_patch.md` section 3.96. Checked with
`check_pierce_walls_026g.py` (Unicorn; `tools/check pierce-walls`). Not run in a game.

## A capture run (patch 176, unreleased)

With `SKHID_CAPTURE=<script>` in the game's environment the game puts its camera at the script's
poses, saves each pose's scene (before the interface, patch 152's PNG) as `<folder>\<name>.png`
and exits; without the variable nothing happens (read once, at a world's first tick). Started with
`-match_replay=` of a map's replay with nobody in it (`srp-map-sur`), the game goes from its start
straight into the map with no server, sign-in, lobby or click; `../scripts/capture/capture.py`
runs the whole thing headless in one command (`../docs/notes/capture.md`, the skill
`skhid-local-game`). Three named lohooks: `game_world.after_move` (the run's clock; order 4),
`camera.apply` (base_game_scene::apply_camera's start, 0x23DDD0: the camera_director's transform
+4h and projection +44h written from the pose, every frame, as resource-porter's camera hook DLL
wrote them) and `render.flash_ui` (the picture; order 2, after patch 152's, now order 1). The
script's lines are parsed once into typed poses (`capture.rs`, a bad line refuses the script: exit
2); the run is one state machine (waiting, settling, asked, over); a picture not saved ends the
game with 1. Nothing a match computes. `cargo test` checks the script, the run and the matrices;
`../docs/notes/client_patch.md` section 3.97. Run in a game: Fire Station (map 39) from the
command, the pictures made.

A `burst` line after a pose (2026-12-09) saves that many consecutive frames from its settle time on
(`<name>-000.png` and on), no rest between them, while the camera moves one step a frame along a
walk, a strafe and a turn (a step is a frame, not a time: the path does not depend on how long a
picture takes to save). A fourth lohook, `postprocess.view_kept` (stage_postprocess::execute's end,
0x1B34ED, ESI its renderer context), keeps each frame's camera as it was drawn (the context's eye,
its view's forward and its projection's jitter, +54A4h, +4E18h, +4F58h), and each burst frame's
line in the log has it, which `capture.py` writes as `<name>.tsv`. The run's states gain
`Bursting { pose, step, saved }`: `camera.apply` places the step and counts it, the picture counts
the frame. Run in a game (map 500, 2560 x 1440, 2026-12-09): one step a frame from the third frame
on, the first two at the pose; the temporal anti-aliasing's jitter in every frame (+-0.25 px,
alternating), so a capture with it on is jittered as a game is.

Fast captures (2026-12-11, `../docs/notes/capture.md`, "Fast captures"): a `next <idle ms> <path>`
line keeps the game in the map after its last picture and takes the next script from `<path>`
(looked for every 100 ms, read, deleted; none in its idle time: exit 0), so one game takes any
number of scripts; a `console <line>` line runs a console line before the pose after it
(`console_commands::execute` 0xEB980, engine-library row `engine_console_execute`); `png stored`
writes the pictures unfiltered in stored deflate blocks. A rest ends when the view is settled
instead of after its time: a fifth lohook, `streaming.update` (order 1, before patch 137's, which
leaves the function and is now order 2), counts texture streaming's launches with nothing in flight
or loaded; after 6 frames from the pose and 4 such launches in a row the eye adaptation is reset
(the postprocess byte lobby scenes use) and 30 frames drawn before the picture; `wait` and the
settle time are upper bounds, `settle time` restores fixed rests. New states `Entering`,
`Steadying`, `Listening`; the step returns an action (console lines, a look for the next script, a
rest's log line and the adaptation's reset, the exit). Without `SKHID_CAPTURE` each of the five
hooks returns at its first look (`STARTED` is `OFF`), as before. The arena grows by 12 352 bytes
(`link_026g.py --sizes`: 3 608 412 bytes, 98.3 % of 0x380000, 61 604 left; main 3 596 060).

Patch 97's connection (`vostok::packet_recovery::Connection`) no longer reads a replay's network
client as a live one: `replay_network_client` is 0x5AB18 bytes and the live client's options
holder is at +1F1C48h, so patches 97 and 125 read past it at every frame of a replay, and a replay's
start crashed when the heap held anything there (2026-11-12, exe+0xA489291). A client of the
replay's class (its vtable, `REPLAY_CLIENT_VTABLE`, told once by `vostok::world::playback_of`) has
no connection. The two other readers of that holder, the local player's place (voice, the world
check's breadcrumb) and a place's name (the lobby), read the options through the client's own
virtual (`engine_match_options`, a live and a replay client alike) instead.

## A hit breaks the breath hold (patch 177, unreleased)

A hit that takes health, of any type and by anyone, ends the victim's breath hold (the owner,
2026-11-21: "when player gets hit they lose their breath holding"; `../docs/notes/breath-hit.md`). The
Rust `breath_hit` hook shares patch 84's site in `base_player::hit_impl` (`player.hit_applied`,
0x2D9CB1, after patch 84). When the victim's held gun's breath machine is holding, the hook spends its
reserve. The gun's next tick then goes to short breathing through the game's own transition, as running
out of breath does, except that the stamina is kept. A simulation change. Checked with
`check_breath_hit_026g.py` (Unicorn; `tools/check breath-hit`). Not run in a game.
## The ported Londons' composition (patch 178, unreleased)

On the two ported Londons the sun lights foliage through as in their donors (0.44a5, 0.32a4), and
the grass is no longer darker than theirs. Their deferred composition pass has a translucency term
0.26g's has not, made of four settings of the environment: direct_translucency_color (times its
intensity), sun_dir_vs_normal_factor, translucency_power and rain_shadow_diffuse_multiplier.

The Rust `composition_v044a` hooks each of stage_composition's eight effects. Each compiles a twin
of its technique with 0.44a5's program (`composition_v044a.ps`, content pack `composition-v044a`)
and its sun shadow named as 0.44a5's programs read it. The twin is drawn only on a frame of a
project whose config has `srp_composition_v044a` (edit list `composition-v044a-1.json`), and the
four values are then sent from that table: one set per project, its donor environment's. The lobby
and every native map draw as before. The game's post-process effects do not touch the four
(`../docs/notes/client_patch.md` section 3.98). Rendering only: nothing a match computes or a world
holds changes. Not run in a game.

## A shot ends the shooter's protection (patch 179, unreleased)

A gun fired ends its shooter's protection at once, in every mode (the owner, 2026-11-22: "when you
start shooting your invulnerability should be removed"; `../docs/notes/shot-protection.md`). The Rust
`shot_protection` hook shares patch 165's site in `base_player::on_fire` (`weapon_stats.fired`,
0x2D7843, after patch 165) and writes -1, no protection, into the shooter's damage model's
`m_invulnerability_time_in_ms`. A second hook at the effect zone's stores (`effect_zone.protect`,
0x31AD0F) leaves through `skip` when that time is -1, so a base's zone moves on a protection that
runs or has run out and never starts an ended one: a player who fired has none until the next spawn.
A simulation change; the world format is unchanged. Checked with `check_shot_protection_026g.py`
(Unicorn; `tools/check shot-protection`). Not run in a game.

## The parallax of 0.44a5 (patch 183, unreleased)

The ported Londons' parallax materials (0.44a5's and 0.32a4's: `flora_2/saksaul_tile_blend_vc`,
`flora_2/l9_anom_tile_top_vc`) keep their parallax at every shading quality but 0. 0.44a5's g-buffer
material compile sets two constants in its parallax block that 0.26g's never sets, and its parallax
programs read both: `parallax_uv_scrolling_factors` (the material's `parallax_u_scrolling_speed` and
`parallax_v_scrolling_speed`, 0 for each missing) and `parallax_uv_scale_factors` (`parallax_u_scale`,
`parallax_v_scale`, 1 for each missing); 0.32a4's does the same. The Rust `parallax_uv` hooks 0.26g's
parallax block (`gstage.parallax`, 0x1DFF85, before t_height_map) and sets them as 0.44a5 does, for
every material with parallax (`../docs/notes/client_patch.md` section 3.100). No program players have
reads them, so their materials draw as before. The materials keep the four fields and the programs
come with the London packs (resource-porter: `client-fields-026g.tsv`, the manifests'
`shader_keys.filled`). Rendering only: nothing a match computes or a world holds changes.

## A use's progress bar ends with the use (patch 195, unreleased)

The hud's use prompt (`root.set_context`) shows what the player can use or a use's progress, and
the game sets it again only when the prompt's text key changes from the last it gave (game_world_ui
+334h); the progress never changes that key. So a use that ended (a death, a finished or broken use)
while the key was the one before the use left the progress bar on screen, in every mode (seen in
Blackout, 2026-11-22). A lohook at `set_using_progress_message`'s start (`use_prompt.progress`,
0x23A430) forgets the key each frame a use shows its progress: the first prompt after the use is given
again and replaces the bar (`../docs/notes/client_patch.md` section 3.101). The hud alone. Checked
with `check_use_prompt_026g.py` (Unicorn; `tools/check use-prompt`); not run in a game.

## The kill marker of a re-simulated kill (patch 191, unreleased)

A kill that this game first simulates in a re-simulation keeps its red kill marker
(`../docs/notes/kill-marker.md`). game_world's tick walks the world's events after the last
kill-cross time (0x1FB6C0). `on_kill_cross_event` (0x233770) draws the marker for the drawn
player's kill, then wrote the time of every event, of any type, as the last. A world load drops the
events after its time and re-simulates them, but the last time stays. So a kill made again at or
before a hit (the same shot's predicted one too) or a battery's user walked before the load got no
marker. The Rust `kill_cross` hook (`kill_cross.walked`, 0x2337FA) leaves through `kept`, past the
write, for any event that is not a kill. A kill shown is still not shown again. The hud's alone:
nothing a match computes or a world holds changes. Checked with `check_hit_marker_walls_026g.py`
(Unicorn; `tools/check hit-marker-walls`). Not run in a game.

## One kill feed line a death (patch 281, unreleased)

The same death could show two to five identical lines, mostly in matches of one to three players
(`../docs/notes/kill-feed-icons.md`, "One line a death"). Each frame the game loads its newest world
(the last 50 ms tick) and steps it to the frame's time without dropping the world events made after
it (game_world_core::move, 0x2D3565); only a late input's rollback drops them (0x2D2FFE). A death in
a tick's last part is so made again by every frame until the tick is stepped whole, each kill event
at its frame's time, and the kill feed's walk (0x1FB660), which skips only the events at or before
the last line's time, showed each once it was 500 ms old. With more players a late input's rollback
drops the copies before then. The kill event now carries its victim's life (+8, the player's
+328h; `kill_feed.weapon_icon`), and on_player_killed's start (`kill_feed.line`, 0x237C70) leaves
through its `ret 14h` for a death of a place and life the feed already showed this match (patch
281's state, emptied at `hud.initialize_match`). The hud's alone: nothing a match computes or a
world holds changes. Checked with `check_kill_feed_once_026g.py` (Unicorn; `tools/check
kill-feed-once`). Not run in a game.

## The taskbar under a fullscreen game after Alt+Tab (patch 83, unreleased)

After Alt+Tab back into a fullscreen game, Windows' taskbar stayed over it: the game is activated
first and made fullscreen again only in a later tick (goto_fullscreen 0x3CFE20), so the taskbar
never saw a fullscreen window activated. A lohook after goto_fullscreen's SetFullscreenState
succeeded (`render_output.fullscreen_back`, 0x3CFE77; a fullscreen output only) marks the window
fullscreen for the taskbar (ITaskbarList2::MarkFullscreenWindow, the list made once), which puts
the taskbar under it whenever the game is in front. The window's z-order and styles are not
touched. Linux desktops do not read that list: not fixed there (`../docs/notes/dxvk-option.md`,
"The taskbar after Alt+Tab"). Not run in a game.

## A shot into a corpse (patch 196, unreleased)

From 0.5 s after a dead player's ragdoll began, one shot that meets it anywhere (as the shooter's
game draws it) plays 0.21's death sound at the corpse for everyone near, and blackens the dead
player's screen and cuts his game's sounds until he lives again; the voice chat and the music stay
(`../docs/notes/corpse-shot-dark.md`). The shooter's game tells it in an input (patch 78's marker
with one of the patterns 20..39, `weapon_pickup::corpse_shot`), which every game reads at
`carry.filter` for the death its victim is dead of at that tick; patch 76's step plays the sound
(`game_world::play_sound` 0x25B940, the pack `death-sound-021d@1`'s composite) and the local
player's view: the hud movie's `root.set_dead_black`, and patch 144's Game share 0. No new site:
patch 76's, 78's and 144's, `player_icons.update_start`, `game.clear_resources` and
`resources.query_done`. Nothing a match computes. Checked: its transition's test; not run in a game.

## A reload left after the magazine is in (patch 205, unreleased)

The game loads a reload's magazine once, at its clip's end (on_animation_end_impl 0x310E40): a reload
left before that end by a melee, a sprint, a weapon switch or a grenade loads nothing, though the new
magazine was seen in the gun ("you put the ammo magazine into the weapon, then do a melee hit and the
ammo is reset to 0", the owner, 2026-11-26). Every magazine gun (states 303, 311, 314: 91 of the 103
live weapons), empty and tactical reloads alike; nothing is lost, the rounds stay in the stack.

Patch 205 loads at the clip's `reload_commit` event, which `reload-commit-1.json` puts at each item
reload clip's seat sound (the magazine set, the belt laid, the shells in: 154 clips), as 0.69d0 loads
at its clips' `shoot` event. The game's own load runs there, without ending the reload; its end
loads again, which changes nothing (a top-up; a chamber-on-reload gun's chambered round goes back
first). Left before the seat: the old magazine, as before. Nothing new in a world. Changes the
simulation (`simulation_changes.tsv`).

The seat changes the rounds mid-clip, and a two-clip reload (314 tactical or empty, 311 one shell or
two) picks its clips from the rounds at each selection of the player's animation (an input, an aim):
in rev74 an empty reload went on as a tactical one from its start after the seat, waiting for that
clip's end, and a double barrel's one-shell reload as a two-shell one ("it is broken when weapon
shoots all bullets and does full reload", the owner, 2026-11-26). Four lohooks keep every pick after
the reload's first to that first one, which the game saves in m_index_of_animation_to_wait (+134h,
in a world too), as 0.69d0 keeps its own; nothing new in a world. Checked with `check_reload_commit_026g.py` (Unicorn; `tools/check
reload-commit`); not run in a game. The addresses: `../docs/notes/client_patch.md` 3.107 and
`../docs/notes/reload-commit.md`.
## A weapon's second sight: the switch, simulated (patch 206, unreleased)

A gun with a second sight (patch 161's `data/srp_second_sight`) switches between it and its main
sight with `scope_next` (5Ah, default Y; Options, Controls: "Switch sight"), as 0.69d0 switches its
aim slots: the key's press is bit 30 of the input; every game, for every player, switches the held
weapon over 500 ms (the blend from the next 50 ms tick, the weapon's tick ends it, putting the
weapon away undoes it); while the switch lowers the aim a shot spreads as from the hip (the dynamic
dispersion zeroed only at an effective aim of 1, the dispersion calculator's three m_aimed reads
unaimed). Each player's two weapon slots' states are saved after patch 78's carry snapshot at the end
of the player's state (11 bytes, `second_sight::Record`; srp-validate reads them). The machine is the
crate `second-sight`; the patch `rust/patches/src/second_sights.rs`, its reads of the game
`vostok/second_sight.rs`, whose `sight` gives patch 161's view the switch (from, to, s). It changes
what a match computes (`simulation_changes.tsv`). Checked with `check_second_sights_026g.py`
(Unicorn; `tools/check second-sights`) and `check_world_roundtrip_026g.py`; not run in a game. The
sites, the state and the world bytes: `../docs/notes/second-sights.md`, "The simulation (0.26g)".

## A line when the game cannot take the mouse (patch 202, unreleased)

A player on revision 72 could not aim in matches (his inputs had no mouse rotation, fire or aim;
the menus worked) until he restarted his PC. The game takes the mouse with DirectInput, in a
match exclusive and foreground; when it cannot (Acquire refused) or cannot read it, every poll
is empty and nothing is logged.

Patch 202 writes one line to the patches' log each time that changes, never per poll:

```text
srp: mouse: cannot take the mouse: DIERR_OTHERAPPHASPRIO (0x80070005), exclusive, another window in front
srp: mouse: cannot read the mouse: 0x80001234, non-exclusive, the game in front
srp: mouse: taken again
```

The code (dinput.h's name when it has one), the level the device is set to, and which window is
in front: the game's, another, or none. A log line only: nothing a match computes. Checked with
`check_mouse_acquire_026g.py` (Unicorn; `tools/check mouse-acquire`); not run in a game. The
addresses: `../docs/notes/client_patch.md` 3.106.

## The mouse read from raw input (patch 271, unreleased)

Players lost the mouse in the game alone until a restart of the PC: the game's DirectInput device
was refused at the exclusive level (patch 202's line), which Windows gives to one window of the
machine at a time, and the engine only asks again. Patch 271 never asks: the mouse's raw input is
posted to a message-only window of the polling thread's own, every poll takes all of it that has
come (as fresh as the device's state was), and where the engine wanted the exclusive level (a
match; the login and the lobby in fullscreen) the system's cursor is pinned to the middle of the
window's client area while the game is in front, and confined to that area, where the mouse moves
it, while a match draws its own cursor there (its Esc menu, the Tab list, the kits). In a window the
menus' cursor follows the system's as before. The same
counts, wheel and buttons as DirectInput's: nothing a match computes. The patches' log says where
the mouse is read from, each change of the window in front, and the first packet. Checked with
`check_raw_mouse_026g.py` (Unicorn; `tools/check raw-mouse`); an earlier version played under
Wine, this one not played, none run on Windows. The rules and the addresses:
[the mouse read from raw input](../docs/notes/raw-mouse.md).

## A second sight's side from the lobby movie (patch 207, unreleased)

The Attachments window puts a weapon's second sight on its left or right side with a toggle, and
tells the exe with `srp_set_upgrade_value(host, upgrade, value)`. No patch took a lobby movie's call
before: the lobby menu's own dispatch knows only its names. Patch 207 takes this one at the start of
lobby_menu::scaleform_callback and sends the lobby `46 05`, the request the decal editor sends for a
decal's place, through the game's own sender (send_apply_decal), then gives the client's copy of the
weapon the kit with the new side (the sender's own write would put the value over the kit record).
The server checks the side and sends the account back, so the window shows the side it holds.

Nothing is sent for a value other than 0 or 1 (one line in the patches' log, once a run), for an
item the inventory lacks, or for a host whose kit does not hold that second sight. Nothing a match
computes. Checked with `check_upgrade_value_026g.py` (Unicorn; `tools/check upgrade-value`); not run
in a game. The addresses and why send_apply_decal and not the decal editor's accept:
`../docs/notes/client_patch.md` 3.111.

## The kit shown, in one call (patch 199, unreleased)

The exe shows the lobby a kit in two calls: its items, then its counts
(lobby_menu::on_profile_changed 0x222330: `root.fill_player_profile_items`, then
`root.update_profile_slots_count`, which names no kit). Revision 72's lobby drew the items at once,
on the counts of the kit shown before. The pockets that kit lacked, or had as artefact containers,
sent their items back, and srp took them off the kit (bug report 2026-11-23: the fourth pocket
emptied on a kit or preset switch).

Patch 199 gives the kit whole. The items' call is not made (`lobby_menu.profile_items`,
0x222A07). At the counts' call (`lobby_menu.profile_counts`, 0x222CA1) the items value gets
`item_slots` (the pockets) and `artifact_slots` (the containers) and is given
`root.fill_player_profile_items` in its place. The stock paper doll opens its slots from those two
before it sets the items.

The lobby alone: nothing a match computes. Checked with `check_profile_kit_026g.py` (Unicorn;
`tools/check profile-kit`); not run in a game.

## Another player's pockets (patch 308, unreleased)

The lobby's "Information about the player" window (the results screen's double-click, the
Rankings' and the rooms' right-click) gets each kit from lobby_menu::fill_victory_screen_player
(0x29E2C0): its items, its pockets (`item_slots`) and containers (`artifact_slots`), and nothing of
a pocket's units, which on_profile_changed gives the player's own kit (`root.set_quick_slot_size`).
The movie drew another player's pockets at five units and with the viewer's skills: an RGD-5 in a
pocket of two showed one cell, an empty one and three red ones, where the player's own lobby shows
one cell, one red and three empty (the owner's report, 2026-12-05); every pocket item of another
player's kit was drawn so (medicines, grenades, traps).

Patch 308, after each kit's `artifact_slots` (`lobby_menu.player_kit`, 0x29E685), gives the kit's
object `pocket_size` (apply_kit_parameter of modifier 11h of that kit on the player's
pocket_slot_size, as on_profile_changed works out the own kit's, its low byte) and
`additional_medicine`, `heavy_grenades` and `heavy_traps` from the kit's own modifiers 43 and 47
(Additional Medicine, Toxic Smoke, Bear Trap). The window's paper doll draws its pockets with them
(`PocketRules.ofKit`); the player's own lobby draws with its own (`PlayerInfo.pockets`), the one
drawing code for both (`ItemRendererQSlot`).

The lobby alone: nothing a match computes. Checked with `check_player_kit_026g.py` (Unicorn;
`tools/check player-kit`); not run in a game. The addresses: `../docs/notes/client_patch.md` 3.132.

## A match of one starts at once (patch 310, unreleased)

The game's time rule (timelimit_rule_core) waits for its players, then counts down the mode
config's `countdown_time` (20 s in every config) with the warmup camera and "Awaiting match
start", and only then begins play. The countdown is the time the others have to load in. A match
made for one place (a private room started by its owner alone: the way a map or a feature is
tried) has nobody to load, and its one player waited the 20 s (the owner, 2026-12-06: "awaiting
match in 1vs0 should not happen at all if possible").

srp marks such a match in its block after the options: tag 12, one byte 1
(`static_info::Start::AtOnce`), decided by the places the match was made with and written into
every static info of it. Patch 310 reads it at the options' read and, in the rule's constructor
(`time_rule.countdown`, 0x317E92: `mov [esi+140h],ecx`), stores a countdown of 0 ms instead of the
config's. The rule's own code does the rest: waiting to countdown at the first entry, countdown
to play at its next tick, the match's start the entry's time, every start event as in any match
(the modes played in rounds too: their first round begins with the match). The server's copy of
the rule counts the same.

A match of two places or more (bots included), an older server's match and a recording made
before carry no entry and count down as before: an older recording replays as it was played, so
no row in `simulation_changes.tsv`. A member who comes to the room later joins a match in play, as
any late joiner, and the match goes on: no second start. The kit is the one chosen in the lobby
(there is no countdown to change it in).

Played in headless games (2026-12-06): alone, play 0.4 to 0.9 s after the game's first
synchronization where the build before took 20.4 s; a second game joining while the first loaded,
seconds into play and minutes into it, and the first player leaving and coming back: one world
each, no resync, the same clock and score in both games. The addresses and the runs:
`../docs/notes/client_patch.md` 3.134.

## A key per item type (patch 149, unreleased)

Sixteen new game actions, unbound, one Options > Controls row each (game group): Onyx, Spring,
Lifebone, the seven medicines, RGD-5, RDG-M, the trap and the oxygen tank, and two more: Next
artifact and Next medkit, the first ready item of the group (`docs/notes/item-hotkeys.md`). A key is a press of the quick-use key (3..8) of the first quick
slot holding its item: at the input builder's end (0x2421B0), before patch 78's chord, the Rust
patch `item_hotkeys` sets that slot's quick-use bit while the game would set it for the slot's
key; nothing of that type, nothing. Only the input bits the game already has: nothing a match
computes. The game's action table ends where the key names begin, so `item_hotkeys_026g.asm`
(block item_hotkeys.data) is the table again, the game's 60 rows (with the rows other patches change:
artefact's default H, patch 78's; hide_interface, screenshot and screenshot_no_ui, patch 152's;
ptt_nearby, patch 66's) and the sixteen (ids 4Ah..59h); `ITEM_HOTKEYS_TABLE_REFS` / `_END` / `_COUNTS` repoint the key
binder's four readers of it. The binder's bindings (one per action id) grow from 48h to 60h:
`ITEM_HOTKEYS_BINDER` makes its allocation, construction, get_binded_action, bind_key's pass and
the save's loop 60h, and moves its game pointer (+360h) after them. The rows are patch 62's
`controls` (62 rows with patch 206's scope_next). `check_item_hotkeys_026g.py` runs the binder's functions and the whole input
builder in both exes (needs Unicorn); `docs/notes/client_patch.md` 3.105.

## The sync log (patch 210, unreleased)

The owner's diagnostic of the desyncs whose first difference is one player's stamina ticked once more
off the 50 ms grid in some games (`../docs/notes/sync-log.md`, "Why"). Players never set its switch:
`SKHID_SYNC_LOG=on` in the game's environment (the owner: `SKHID_SYNC_LOG=on ./Skhid-local.sh launcher`;
Windows: `set` it before `Skhid.bat`; run.py passes it on when it is started with it), read once.
Each input applied off the grid, each animation (and stamina) tick an input makes off the grid or a step
makes from an off-grid time, and each world the server sends is a line of the run's patch log, live or a
replay after which load; 20 lines a second of game time at most. In Freeze Tag, once a second while the rule shows an enemy of the
viewer on the map, a line says whether the minimap tested and listed him, and how far he is. It only reads (`tools/check sync-log`:
the three sites' registers and memory the original's, off and on); off, a hook tests one cell.

## Keys in texts (patch 212, unreleased)

A prompt names the key the player has bound, in his language, never a key written into the text.
The game's localizer, text_translator::expand_text (0x1FEF90), runs on every text translate_text
(0x1FF0F0) gives: the texts each movie is handed (set_localization_data), messages, prompts. It
made `{USE}` the key bound to Use and any other `{NAME}` nothing, so srp's own texts wrote their
keys out ("Press Y while aiming", "press F9"), right only for the default keys.

- **`{NAME}` is the key of the action NAME.** `EXPAND_TEXT_NAMES` makes the jne at 0x1FF037 a jmp:
  every name goes to the path of an unknown one (0x1FF0AB), where the lohook
  `text_translator.expand_name` (`key_prompts.rs`, `vostok/key_text.rs`) finds the action of that
  name (ASCII case aside) among the key binder's bindings (game+5344h, patch 149's 60h, each its
  action table row), takes its first key, else its second, names it as the game's Settings do
  (game_options 0x201CF0, the stock USE): the first row of the key names' table (0xA74FA0) with
  its code, that row's name translated ("kE" -> "E", "mouse1" -> "LMB", "kSPACE" -> "Leertaste"),
  and exits to 0x1FF087, which appends it. An action with no key (or a key no row names) is
  `st_srp_key_unbound`'s text ("unbound", "клавиша не назначена"); a name of no action is
  nothing, as before; `{{` is a brace. The stock USE path (0x1FF039..0x1FF0A9) is no longer run.
  The key is the physical key's name the Settings and the Bindings window show, not the letter a
  keyboard layout prints on it (the game names keys so everywhere).
- **The texts follow a rebinding.** The hud is handed its texts once a match
  (game_world_ui::set_localization_data 0x2346E0, from initialize_resources) and the lobby once
  its movie is loaded (lobby_menu::set_localization_data 0x286260, from on_render_scenes_ready),
  with the keys of that moment: a key rebound in the Settings (in a match too) stayed the old one
  in them. `hud.texts` and `lobby_menu.texts` (both functions' starts) keep the movie and the
  bindings it is handed its texts with (every binding's two keys' codes); each frame of the scene
  (`player_icons.update_start`, first of its chain; `lobby_menu.update_ui` 0x220A00) compares
  them with the bindings now and, for the same movie, calls the game's function again, which hands
  the movie every text anew. A movie not yet handed its texts is left to the game. The hud's
  `set_localization_data` shows a shown offer's text again (`refresh_context`), so the artefact and
  weapon prompts change at once; the lobby's texts are read when shown.
- **The texts.** `localization_026g.py`'s `KEY_ACTIONS` are the actions a text may name (`USE`,
  `SCOPE_NEXT`, `HIDE_INTERFACE`), in capitals, with their default keys; the localization check
  fails any other `{...}`, a default key that is not the action table's
  (`item_hotkeys_026g.asm`), and a dictionary that lacks the texts a named key may become.
  `expand_keys` makes a text as the exe does, for the Ruffle harnesses (`harness_text.py`, the
  weapon kit's, the artefact carry's). The stock prompts already wrote `{USE}` (`st_pickup_item`,
  `st_put_item`, `st_artefact_take_teammate`, `st_weapon_pick_up`, ...); srp's second sight hint
  names "Switch sight" ({SCOPE_NEXT}) and the replay's start "Hide interface" ({HIDE_INTERFACE}).
- **Checked:** `check_key_prompts_026g.py` (Unicorn, `tools/check key-prompts`): translate_text and
  expand_text whole in both exes over a made-up dictionary and a key binder of the exe's own action
  table and key names: the build names every action's key (its default, rebound, the second key
  alone, unbound, any case), nothing for other names; the original Use alone (its unbound one a
  fault); every placeholder of the dictionaries is an action of the build. The artefact carry's
  Ruffle harness (`tools/check artefact-carry`) shows every language's prompts with Use on E, on F
  and unbound, a shown prompt following new texts at once. Not played in the game.

## The world of a tick (patch 211, unreleased)

For the match server's desync capture (`../docs/notes/desync_capture.md`): the moment the games'
hash reports disagree, the server asks a game of each side for its world of that very tick. The
snapshot upload answers a request with the world of the moment, the event horizon's, the oldest the
game keeps, so the tick a report names is gone by the time the request comes. Now:

- every world `game_state_history_item::hash` (0x325150) serializes goes, the moment it is
  serialized (`world_hash.serialized`, 0x3251DC, after the call 0x324BE0 at 0x3251D7), into a ring
  of the last 32 ticks (about 1.6 s): 640 KiB of `patches.state`, taken with the image, never
  allocated; a tick serialized again (a rollback changed it) keeps its newest world; a world that
  does not fit at the pool's end goes to its start, and the worlds whose room it takes go. Ten of the
  largest worlds a game makes (0xF000 bytes) fit, about 32 of a full match's (20 KB);
- an upload request (0xF6) of 1 and a tick (`srp_validate::messages::UploadRequest`) uploads the
  ring's world of that tick, in the snapshot upload's chunks (`u32 time, u16 offset, u16 total`,
  480 bytes at most, flag 0x40 cleared; the packet pool's room for every chunk asked first), at the
  dispatcher's case 0xF6 (`upload_request.case`, 0x27A4F4, its exit the case's end 0x27A5AB);
- anything else (srp's one byte, a tick the ring does not hold, no room in the packet pool, a
  connection not in the live match) goes on to the snapshot upload exactly as before;
- the game says it answers so in its 0xD8: `late_join_026g.asm`'s `connect_capability` sends 0x86
  (0x87 with `-debug_hash_mismatch`) where it sent 0x82, the bit 0x04
  (`srp_validate::messages::EXACT_WORLDS`). An earlier game refuses a 0xF6 of two bytes (the message
  check), so the server sends one only to a game that said so, and asks the others as before.

Nothing the game simulates, hashes or uploads otherwise changes: the hash hook only copies the bytes
hash() made. `tools/check exact-world` runs both sites beside the original exe (Unicorn): the hash
site's registers and memory the original's for worlds of 19 123 to 0xF000 bytes; a request for a held
tick uploads that tick's world byte for byte (42, 128 and 40 chunks); one byte, a tick not held, a pool
too full, two bytes not 1 and a connection state other than 2 reach the snapshot upload's request hook
with the registers and memory the original's, and nothing is sent.

## A filter whose temporary target was not made (patch 216, unreleased)

A player's game on revision 73 crashed in an Artifact Hunt match (2026-11-26, the crash
`SRP-crash-20261126-205002-270`, AMD, Windows 10, 2560x1440) reading 10h at 0x2B3777, in
Scaleform's `HAL::PopRenderTarget`: the render-target stack's entry under a filter's own target
held no target. A filter draws its content into a temporary target (`HAL::PushFilters`:
CreateTempRenderTarget, then PushRenderTarget), then the filter of it into the target below
(PopFilters, drawUncachedFilter, whose PopRenderTarget takes it off). When Direct3D makes no
texture or view for it, CreateTempRenderTarget returns 0, which the stock code pushes anyway; and
drawUncachedFilter returns at once for a primitive without a target, never popping it. The null
entry stays, and the next filter's pop reads through it. Stock code, any movie's filters; what
Direct3D refused (a size past its limit, no memory) the report does not say.

Patch 216 hooks the two returns of that call:

- PushFilters: nothing is pushed; the masks' state is set again and HS_DrawingFilter cleared, as
  the filter's end would, and the filter's content is drawn without the filter that frame;
- drawCachedFilter's pass of a primitive cached one pass from its target: that pass is not drawn
  (the element is missing that frame) and the primitive's cache is let go, so the next frame draws
  it from the start.

Each failure writes a line, the 1st, 10th, 100th, ... of a run, with the size asked for:

```text
srp: scaleform_temp_target: a filter's temporary target (45 x 45) was not made: drawn without its filter; failure 1
srp: scaleform_temp_target: a cached filter's last target (45 x 45) was not made: not drawn this frame, its cache let go; failure 1
```

The interface's rendering only: nothing a match computes. Checked with
`check_scaleform_temp_target_026g.py` (Unicorn; `tools/check scaleform-temp-target`); not run in a
game. The addresses: `../docs/notes/client_patch.md` 3.113.

## A 0.69d scene's local probes as 0.69d composes them (patch 203, unreleased)

On a ported 0.69d map (Rudnya v0.69) the light between two abutting interior probes is 0.69d's,
not a bright seam (the tester's church nave, 2026-11-23: "strange light line in the middle").
0.69d averages the probes of its local tier by their weights and shows the global tier only where
the local weights leave room; 0.26g lerps every probe over the ones before it, so the outdoor
light of the global probes showed through the falloff bands where two local probes meet.

The 0.69d converter marks a local probe by a radius below 0 (resource-porter, `local_probe_radius`).
In a scene whose environment carries a 0.69d marker (`mie_fog_base_height` 33000 + its level, the
lobby room 33100), the Rust `probe_tiers` draws such probes, which the sort puts after every
global one, three more times after the globals: their weights into `$user$accum_ambient_lights`,
then the light under them damped by what the weights cover, then their light shared by the
weights. The four box probe effects compile six more techniques for it with three program
families of the lighting pack (three-maps-021-lighting@16, `environment_probe_tier_*`). Any other
scene, and any probe of a radius at or above 0, draws as before (stock level_07 has a probe of
radius -0.4: it stays 0.26g's). The exe patch, the lighting pack and the map's pack ship together.
Rendering only: nothing a match computes or a world holds changes
(`../docs/notes/probe-tiers-069d.md`, `../docs/notes/client_patch.md` section 3.108).

0.69d's detail tier (layer 2) is drawn over the local one (the owner's report at School, 2026-11-29:
"a shadow that pops in near the dark room", the hard edge of a detail probe 0.26g lerped): the
converter writes a detail probe's radius below -1024, which the sort puts after every local probe,
and the draw runs the detail tier's three runs after the local tier's, from its first probe on,
with `$user$accum_ambient_lights` cleared to 1 between them; its damp scales everything under it by
what the detail weights cover, as 0.69d's `compose_local_probe_lighting.ps` scales the local tier.
The techniques now compile with the lighting pack's `environment_probe_tier_falloff_*` families
(three-maps-021-lighting@28), which draw 0.69d's whole falloff from each tiered probe's shape (box,
cylinder, sphere), `attenuation_power` and `gradient_attenuation`; the converter marks every layer 1
and 2 probe and packs them into its radius's fraction. The engine adds a tie-breaker of 0 to 0.1 (a
hash of the probe's address) to every probe's radius before it sends `light_range`, which scrambled
that fraction (@25's programs decoded it there: rounded patches, washed-out rooms), so at each tiered
pass the patch reads the radius with the tie taken off and sends the code as `light_range` and the
side width as `inner_radius` (`check_probe_tiers_026g.py`, the `probe-tiers` check). The exe needs
@28's programs and the content of the converter that packs the code.

## An additional model takes its item's camouflage (patch 217, unreleased)

The owner, 2026-11-27 (revision 74): "applying camo to exoskeleton doesn't paint legs". The game
bakes an item's camouflage into the item's own surface (`part_name`) alone. The character's cook gives
each of its `additional_models` a record with no camouflage and no bake flag, and bake_decals bakes
only flagged records. The Duty and Freedom exoskeleton bodies (1805, 1807) draw their legs as an
additional model, so exo-camo@1's legs masks were never used.

Patch 217 hooks the end of each kit slot of the cook (`skin_cook.item_done`, 0x20563D). When the
slot's item bakes a named camouflage, each additional model whose entry says `camo_available: true`
gets:
- the item's camouflage layer;
- the bake flag;
- a bake name of the camouflage's file name and the model's (`camo_atlas_m81_woodlandduty_03_legs_s1`);
- never the item's decals.

The surface's own `<diffuse>_aoac` mask decides what is painted, as for the item. An entry without the
key, every stock one, is as before. exo-camo@2 sets the key on both bodies' legs.

Entries that do not tell which record is whose (an entry that is no table) paint nothing and write:

```text
srp: additional_camo: an item's camouflage not given to its additional models: its additional models do not tell which record is whose; refusal 1
```

The look only: nothing a match computes. Checked with `check_additional_camo_026g.py` (Unicorn;
`tools/check additional-camo`); not run in a game. The addresses: `../docs/notes/client_patch.md` 3.114.

## The combined skin's name says each item's model (patch 349, unreleased)

The owner, 2026-12-11 (revisions 91 and 92): a Keeper vest without the Keeper of the Sun camouflage
drawn red, as with it; then, after a release, the camouflage put on and the vest not red.

The character's cook asks for a kit's combined model by a name of the worn items' dict ids (`%d_` a
slot, 0x2051AC; `0_` an empty one; `skin_cook_frame.skin_name`, asked for at 0x20579F), and the
resource manager gives every request of one name the model it made first. An armour piece's own
camouflage (`../docs/notes/premium_armour.md`, "Looks") sets the piece's `base_model` to the retired
copy's: the same dict id, another model. Until the copies were retired (2026-12-07) a look was an
item of its own, with its own dict id, so the name told them apart.

Patch 349 hooks the end of each kit slot (`skin_cook.item_done`, 0x20563D, after patch 217's handler):
a slot that made a record adds its entry's `base_model` to the name, as `M`, eight upper-case hex
digits of the path's hash, and `_` (upper case: patch 123 looks for a face's `f<n>_` in the name).
The entry is the cooked config's, with the item's modifications and its upgrades', so the name says
the model that is drawn. A name with no room left (104h bytes) stays as it is, with one log line:

```
srp: skin_models: the skin's name has no room for a model; refusal 1
```

The look only: nothing a match computes. Built (the exe links, the site's chain is patch 217's
handler then this one); not run in a game.

## The player's weapon view (patch 219, unreleased)

The owner, 2026-11-27: some players prefer revision 73's sights, and "it shouldn't be old/new, it
should be more customizable". Settings → Gameplay: under the "World FOV:" slider, a "Weapon view"
button (the tab's standard one) opens a window in the Settings' skin, as the Key bindings window, with
five values kept in user.cfg (also console variables):

- `srp_weapon_fov`: the held gun's angle at the hip, a rifle's degrees (40 to 100, 65);
- `srp_weapon_fov_aimed`: fully aimed over iron sights and collimators (20 to 65, 32.5);
- `srp_weapon_fov_scope`: through magnified scopes (16.25 to 32.5, 32.5);
- `srp_weapon_fov_world`: everything held at the world's projection, as before revision 74 (off);
- `srp_sight_distance` ("Sight distance", "+ farther, - closer"): centimetres along the eye's line
  from 0.69d0's eye, -20 to +50, aimed over iron sights and collimators (0); never nearer than 6 cm
  to a collimator's reticle, nor iron sights nearer than the nearer eye a release drew.

Each gun keeps 0.69d0's own ratio to the angles; the 14 guns with an optic of their own are as before.
The defaults are revision 74 bit for bit; the checkbox is revision 73's projection. A saved
value takes effect at the next frame, in a match too.

Patch 161's lens is scaled by the angles or left off. Patch 219 registers the values, answers the
Settings and moves the hands' aim alignment by the sight distance along the eye's own line: the
`calculate_aim_alignment` result with a larger `aim_offset` (`hands_ik.aim_alignment`,
`hands_ik.aim_aligned`). The rows of `srp_weapon_views` (weapon-view-069.json) carry each moved gun's
revision 73 iron-sight `aim_offset` (`aim_offset_026g`), the iron sights' nearest. Its texts are eight
keys in every dictionary.

The look only: the camera, the shot, the recoil, the spread and what a world holds are the game's;
no `simulation_changes.tsv` row. Checked with Unicorn (`check_attachments_026g.py`,
`check_weapon_view_options_026g.py`) and Ruffle (`../scripts/hud-options/check.sh`); not run in a
game. The reasoning: `../docs/notes/weapon-view-settings.md`, `../docs/notes/client_patch.md` 3.115.

## The sun's shadows after a camera cut (patch 222, unreleased)

The game keeps each sun cascade's static casters from frame to frame (`r_use_csm_scrolling`, on):
the cached depth is scrolled to where the cascade moved, and only a caster the cascade did not
hold the frame before is drawn again (`../docs/notes/renderer-026g.md` 4.5). After a jump of the
eye of about 40 to 50 m a caster both places' cascades hold is neither drawn again nor carried by
the scroll, and its shadow stays gone until the eye has been far enough away for it to leave the
cascade. School (v0.69)'s ground at terrain_06 is shaded in 0.69d and when the camera starts there
or walks there from the gym (1 m steps), and sunlit after the camera jumped there from the gym
(42 m), from 40, 42, 45 or 50 m along +x and 42 m along +z (headless captures, patch 176's rig,
2026-11-28); 30, 35, 60 and 70 m along +x, jumps along -x and -z and a turn on the spot keep it.
`r_use_csm_scrolling off` keeps it too. In a match the eye jumps at a respawn, on the death
camera and at a spectator's switch to another player: stock code, any map.

Patch 222 hooks stage_shadow_direct::execute after it placed the cascades
(`shadow_direct.cascades_placed` 0x172FBF). When the eye (renderer context +54A4h) moved over 2 m
since the frame before, it sets the stage's own cache reset for that frame (+2Ch 1, its count +2Dh
101): the stage flushes every cascade, draws every caster again, and caches from the next frame,
as it does at its start and when the sun changes. A walk, a sprint or a fall moves the eye
centimetres a frame; the cost is one frame's static casters drawn again after a cut.

Rendering only: nothing a match computes. Checked with `check_sun_shadow_cut_026g.py` (Unicorn;
`tools/check sun-shadow-cut`) and with captures: the gym's jump and the back-and-forth keep
terrain_06 shaded with it, sunlit without it. Not run in a game.

## A Flash texture's staging copy (patch 253, unreleased)

Scaleform's D3D1x renderer writes an image's pixels into its texture through a staging texture
(usage STAGING, CPU write): `MappedTexture::Map` (0x2BD2F0) makes one for each of the texture's
hardware textures the first time it is mapped (0x2BD4D3..0x2BD51D: CreateTexture2D when the
record's +10h is 0) and `MappedTexture::Unmap` (0x2BD720) unmaps it and copies the whole of it into
the texture (CopySubresourceRegion, no box). The staging texture stays in the record until the
texture is destroyed (`Texture::ReleaseHWTextures` 0x2BCD70). Every image the Flash UI uploads this
way, which is every image that needs a conversion on its way in (the embedded bitmaps of the lobby
and the match movies, the icons the lobby slices from its sprite sheets), keeps a second copy of its
pixels in memory the CPU maps: in a 32-bit process, its address space.

Patch 253 hooks Unmap past its copies (`scaleform.texture_unmapped` 0x2BD82B, `mov eax,[esi+4]` /
`mov [eax+2Ch],edi`, replayed) and releases the staging textures of a texture the CPU never writes
again: one whose ImageUse (+26h; the values are the 0.21d PDB's) has none of Update (10h),
PartialUpdate (20h), MapSimThread (40h) and MapRenderThread (80h). Such a texture is mapped once,
for its upload; were it mapped again, Map makes the staging texture again as it did the first time.
It also releases them for a texture with MapRenderThread and RenderTarget (480h: most of the
lobby's images, written on the render thread), since Map copies such a texture
into its staging texture before every write (0x2BD52A..0x2BD5A0, CopyResource) once it has found the
device's feature level 10.0 or higher (its answer at 0xADD3C7, worked out once, 0x2260B03 set). Any
other texture that is written again (the glyph cache's, Update; a drawable image's) keeps its copy,
since a later partial write is copied back whole. Nothing drawn changes.

## The material effects cook's second array (patch 233, unreleased)

`material_effects_instance_cook::query_effects` (0x135C20) makes two arrays with `new[]` from
the render's allocator, the stage indices (0x136133) and the variant masks (0x136175), each the
requests' count of u32 after an 8-byte header, and binds both into its callback
`on_effect_ready` (0x1363C0, `ret 14h`: the arrays its third and fourth arguments; the only
reference to it is query_effects' bind at 0x136296). The callback reads the masks by value
(0x13651A) and at its one exit frees the indices (0x136F3C..0x136F72) and cook_data, never the
masks. Every material effects instance a load makes leaves one block in the render arena for the
rest of the game: in the owner's memory profiles the site 0x13617A holds 31 678, 62 590, 90 280
... 248 405 blocks after matches 1, 2, 3 ... 9 (4.2 MiB in blocks of 16 to 40 bytes, spread
through the arena; its largest hole is what a 4 MiB texture level needs, the 2026-11-08 crashes).

Patch 233 hooks the exit's join (`material_effects.effect_ready_end` 0x136F7C, after the first
array's free and its null skip at 0x136F49; `mov esi,[esp+38h]` / `cmp byte [esi+0Ch],0`,
replayed) and frees the masks there with the game's free (`engine_free` 0x1539D0, the render's
allocator [1F1D960h], the block 8 bytes before the array).

Memory only: nothing drawn or computed changes.

## The IK solver's locator names without vsnprintf (patch 226, unreleased)

Every restore of a world activates each player's weapon again, and its
hand_to_weapon_ik_solver::set_weapon_locators (0x392AE0) asks the weapon's model for sixteen
locators by name ("LeftHand_idle", "RightHand_reload_pivot", ...), each name made by
fixed_string<32>::createf (0x20B410) through the CRT's _vsnprintf_s. The formatting alone was about
1 % of the simulation thread in the 16-player replay of match 4424 (revision 75).

The patch (`locator_names_026g.asm`, a `code` hook of the Rust patch locator_names at createf's
start; set_weapon_locators is its only caller) writes a "%s" and text with no '%' in it, a non-null
argument and at most 31 bytes in all directly: the argument's bytes, the text's, a NUL, and the
string's begin, end and capacity as the original leaves them. Any other call goes to the original.

Nothing a match computes changes: no row in `simulation_changes.tsv`. Checked with
`check_locator_names_026g.py` (Unicorn, the CRT's _vsnprintf_s a model of "%s" and "%%"): createf on
the game's sixteen names and 3000 made-up formats, set_weapon_locators whole on 200 made-up models;
the same strings, names asked, records and registers. Measured: `../docs/notes/client_patch.md` 3.118.

## The broadphase's ray walk with its stack on the stack (patch 225, unreleased)

Every ray test and convex sweep of the physics world walks the broadphase's two trees with
btDbvt::rayTestInternal (0xB5CA0): the character controllers above all (step_down, step_forward and
can_straighten sweep each player's capsule several times a step, again at every re-simulation and
partial step). In the 16-player replay of match 4424 (revision 75) it held 14 % of the simulation
thread's samples, half of them in the allocator: its stack is a btAlignedObjectArray of 128
pointers, allocated, zeroed and freed on every call, and each node's two boxes are stored as floats
and read back as 16 bytes (a store-forwarding stall each).

The patch (`dbvt_ray_026g.asm`, a `code` hook of the Rust patch dbvt_ray at the function's start)
walks the same tree the same way: 256 pointers of its own frame, the per-axis choice of bounds made
once a call, the boxes in registers; the same float operations on the same operands (SSE floats, as
the original's), the same compares, so the same leaves reach the callback in the same order. An
internal node whose children no longer fit walks its subtree in a call of its own: the stack is
LIFO, so that subtree's leaves come next in the original too.

Nothing a match computes changes: no row in `simulation_changes.tsv`. Checked with
`check_dbvt_ray_026g.py` (Unicorn: btDbvtBroadphase::rayTest whole in both exes on 3000 made-up
trees and rays and 340 deep ones, where the patch walks subtrees in calls of its own: the same callback
calls, the same kept registers; the original's 6236 allocations freed, the patch's none). Measured: `../docs/notes/client_patch.md` 3.117.

## The god rays once a frame (patch 223, unreleased)

stage_atmosphere::execute ends with the god-rays pass (0x1A5520) in both of the renderer's
atmosphere stages: the sky's (slot 10, before the composition) and the geometry's (slot 12,
after it). Each draws the mask from the linear depth into target 5 (R8, half resolution), the rays
from the mask and the sun into target 6 (R11G11B10F, half), and target 6 over generic0
(`../docs/notes/renderer-026g.md` 8). The composition between them writes neither target, nor the
depth, nor the constants the two shaders read, so the geometry stage's mask and rays are the sky
stage's, byte for byte.

Patch 223 hooks the pass past its gates and its marker (`atmosphere.god_rays_mask` 0x1A5562).
After the sky stage drew them for a scene view, the geometry stage's pass for the same view goes
to its apply (0x1A56EC) and draws only that; otherwise it draws all three as before. A frame whose
sky stage did not draw them (a 0.21 map, patch 130; the stage off) draws them in the geometry
stage as before. Both applies stay: the picture is the one the game drew.

Rendering only: nothing a match computes.

## The sky's forward stage copies the scene only for its models (patch 224, unreleased)

stage_forward::execute copies generic0 into generic1 (CopyResource, 0x1ABAAD) before it draws
its forward models, which read the copy. The sky's stage (slot 13) copies also when it lists no
model, and then draws nothing: on a map without forward sky models, a full-screen copy of the
scene each frame that nothing reads. The next reader copies first: the reflections' stage (slot
14) copies before it draws and draws nothing without water, and the opaque forward stage (slot 15)
always copies (`../docs/notes/renderer-026g.md` 9.2).

Patch 224 hooks the stage before the copy (`forward.copy` 0x1ABA55) and, for the sky's stage with
no model, goes past it to its marker (0x1ABADE) with ESI 0, as the copy's span leaves it. The
opaque stage keeps its copy. The picture is the one the game drew.

Rendering only: nothing a match computes.

## A sun cascade that did not move keeps its cache (patch 230, unreleased)

Each frame stage_shadow_direct::execute rebuilds every cascade's map from its cache: a
copy_shadow_map draw that writes depth (the cache moved by the cascade's scroll), then it clears
the cache, draws the static casters new to the cascade into the map, copies the map back into the
cache with CopyResource, and draws the moving casters (`../docs/notes/renderer-026g.md` 4.5). A
cascade whose scroll is 0 gets the cache unchanged from the draw, byte for byte, and if no static
caster is drawn into the map the copy-back writes the cache with what it holds.

Patch 230 hooks the four steps. For a cascade with a scroll of 0 (all three axes) while the
copy-back is the CopyResource one (feature level 10_1 and r_csm_depth_stencil_copy, as the game
runs), the map is made by CopyResource from the cache and the draw is skipped
(`shadow_direct.scroll`); its cache is not cleared (`shadow_direct.cache_clear`); a static caster
drawn into its map (`shadow_direct.static_draw`) keeps the copy-back, else it is skipped
(`shadow_direct.cache_copy`). A cascade that moved does as before. The state is one value a
cascade, set at its scroll and given back at its copy-back, so nothing is carried to the next
frame.

Rendering only: nothing a match computes.

## The sun's shadow from one cascade into the next (patch 341, unreleased)

The sun's shadow is drawn a cascade at a time: the stage marks each pixel by the nearest cascade
whose volume holds it, then draws one full-screen `sun_shadow` pass a cascade over its own pixels,
from its own map (`../docs/notes/renderer-026g.md` 4.6). Where two cascades meet, the map's texel
and the filter change at a line that moves with every step and turn of the eye.

Patch 341 gives each cascade's pass the next cascade's map, its view-to-shadow matrix (transposed,
as the stage sets its own) and its depth bias, under names the game's programs do not have
(`t_cascaded_shadow_map_next`, `view_to_shadow_next`, `z_bias_next`): two constant hosts registered
in the stage's constructor (`shadow_mask.constructed`), and the three set in the stage's second loop
after the pass's own constants (`shadow_mask.cascade_constants`), through the same
`set_overwrite` (0x3D6960) and `set_ps_constant` (0x132A90) the stage uses. The last cascade gets
none. The programs of the pack `sun-shadow` (`../shaders/sm_4_0/sun_shadow.ps`) read them to mix a
cascade's rim with the next cascade; with the stock programs nothing changes.

Rendering only: nothing a match computes. Address space: two constant hosts and no new buffer.

## A sun cascade's cached casters found by a table (patch 326, unreleased)

Each frame stage_shadow_direct::execute splits each sun cascade's casters for its cache
(r_use_csm_scrolling, on; `../docs/notes/renderer-026g.md` 4.5): a caster the cache keeps
(is_cached_caster 0x172BF0) is searched in the cascade's casters of the frame before by `find`
(0x1762E0), a walk of that list from its start to the first caster with the same surface. It is
left out when that caster lay inside the cascade, drawn into the map otherwise; a caster the cache
does not keep is drawn every frame. A caster new to the cascade walks the whole list, so the split
costs about the cached casters times the casters of the frame before: 0.3 ms of the render thread
at 5 players, 0.9 ms at 16 (each player's surfaces are casters of every cascade that holds them).

Patch 326 (`shadow_direct.split`, 0x173261: the loop's walk of one cascade, after it emptied the
cascade's two lists) walks the cascade itself, as the game does: the same calls of
is_cached_caster and push_back (0x176000), in the same order, with the same casters. Only the
search is different: a table made once a cascade from the frame before's list, by surface, holding
the first caster of the list with that surface, which is what `find` returns. So every caster goes
to the same list as before, in the same order, every frame. The walk is left to the game for a
list longer than its room of 4096 casters (only after an assert of push_back let it through) or a
caster without a surface. The table is 16 KiB on the render thread's stack, made for each cascade:
nothing in the arena.

Rendering only: nothing a match computes. Checked with `check_shadow_caster_find_026g.py`
(Unicorn; `tools/check shadow-caster-find`) and the patches crate's tests. Not played.

## The armour rolls of movement (patch 228, unreleased)

Three of the four rolled armour kinds of 2026-11-29 move a player (`../docs/notes/built-in-bonuses.md`,
"Rolled kinds of srp's"; the third, the body armour's slow from bullets, is patch 54's list 42 as it is).

- **Crouch-walk speed** (trousers, 1380-1384, +4..+12 %). The speeds are per state
  (`player/movement_speed/{desired,minimal,default}/<state>`, ratios to default kept by the loader
  0x2F0B00 at the player's +15Ch and +190h) and no player modifier is per state. The kit carries it
  on srp's own modifier `srp_crouch_speed_modifier` (patch 229).
  `movement.ratios` (0x2DBB93, `add esp,10h / cmp byte [ebp+14h],0`, after both picks of 0x2F0980)
  multiplies the desired ratio (XMM0) and the minimal one ([ebp+8]) by 1 + that value when
  0x2F0980 took a crouch state: a crouched posture ([ebp+0Ch] not 0), a direction that moves (EDI;
  0 and 1 are none), not the sprint ([ebp+10h] 3).
- **Backpedal speed** (trousers, 1390-1394, +4..+12 %; srp's `srp_backpedal_speed_modifier`). At
  the same site the ratios are times 1 + that value when 0x2F0980 took a backward state
  (`walk_back`, `walk_aim_back`, `crouch_back`, `crouch_aim_back`: EDI 24, 25, 30, 31, 36 or 37,
  heading 3 of its table 0x2F0A34), a crouch back times both factors. The sprint's one state,
  `sprint_fwd`, is the mode 3's whatever the direction: it keeps its speed.
- **Movement while aiming** (boots, 1370-1374, +2..+6 %; Battle stance). Aiming, movement_speed took
  the lower of v x (1 + S4) and v x (1 + S4 + S20) (0x2DBC47): a bonus on 20 never counted.
  `movement.aimed` (0x2DBC42, `movss xmm1,[ebp+14h]`) sets XMM0 to the second, which the replayed
  compare then keeps: aiming moves at v x (1 + S4 + S20), a slow on 20 as before.

A match computes it (every game moves every player alike): the `next` row of
`simulation_changes.tsv`. Checked with `check_movement_bonuses_026g.py` (Unicorn; `tools/check
movement-bonuses`). Not run in a game.

## The ambient occlusion's contact program (patch 240, unreleased)

The owner, School (v0.69), 2026-11-29: "r_ambient_occlusion is broken again the same way it was on other
maps", "might even be engine fault"; then "fix all". 0.26g's two SSAO programs offset their samples in
screen space and test them against the depth ratio (`../docs/notes/renderer-026g.md` 5.6): a flat
surface seen at a slant occludes itself, a far object rings what is behind it, nothing fades with
distance, and quality 1 turns its kernel by a 4 x 4 texture tiled every 8 pixels, a third of which
the 3 x 3 filters after the pass leave: a square grid on every map at quality 1 (native School's
corridor: the grid's share of the frame's detail 8.51/1000, 2.84 with the occlusion off). 0.69d draws
another kind (ssao_generate.ps): samples within a radius in metres, counted by their angle to the
surface's normal less 0.25, faded out from 20 to 50 m.

Patch 240 draws 0.69d's program instead, as new families of the pack `ao-contact`
(`../shaders/sm_4_0/ssao_contact.ps`, built by `../shaders/ao.sh`; no stock blob is replaced):
`ssao_contact` (8 samples, 301 instruction slots, 16 fetches; 211 and 12 at @1) for quality 1, where
0.26g's takes 397 and 35, and `ssao_contact_hq` (16 samples, 455 and 24; @1 349 and 20) for quality 2
and 3, where 0.26g's takes 769 and 99. Its turn and radial phase change over a 3 x 3 tile of the half-resolution target, which both of
0.26g's filters (3 x 3 texels) take out whole: no tile is left on the screen. The environment's
`ao_radius` is its radius in metres and `ao_saturation` x 4 its exponent: 0.69d's own `ssao_radius`
and `ssao_intensity` for a 0.69d map (1 and 4; School 2 and 3), 1 to 1.5 m and 4 to 5.2 on native maps.

The effect (effect_ssao_accumulation) compiles its two techniques a second time with the new
families after its own (techniques 2 and 3; `ssao_accumulation.compiled` 0x1CE920 back to technique 0's
start 0x1CE5DE, the PS name rewritten at each begin_pass 0x1CE638, 0x1CE7B6: patch 203's way), and the
pass (stage_ambient_occlusion::execute) applies 2 or 3 instead of 0 or 1 (`ssao.technique` 0x17DA44,
ECX before its store into the effect's +5620h) on a map whose environment's ao_radius (scene view
+28Ch) is 0 or more. A map with ao_radius below 0 keeps 0.26g's programs, which `ssao.parameters`
(0x17DA8B) sends the radius's magnitude: the per-map switch, in the map's own project (on the 0.21
ports quality 1 is then the lighting pack's guarded copy, 0.21's own program; with the switch on,
patch 240's technique runs and that copy does not). `r_ambient_occlusion_quality 0` runs no pass, as
before.

Its angle test takes the surface's shape, not its bumps (`ao-contact@2`, Chemical Plant (v0.11)'s
tiled walls, 2026-11-29). @1 took the G-buffer's normal, which carries the normal maps and the meshes'
smoothed vertex normals: a diagnostic build drawing where it is more than 25 degrees off the normal
rebuilt from the depth target shows only edges and the tiles' grout, but drawn as 1 - 2 sin of the
angle it shows every tile's groove and the pillars' triangles (10 to 25 degrees, past the test's 0.25,
14.5 degrees), so a flat wall's neighbours in its own plane counted as occluders. The same build with
the normal's x or y flipped, or turned by the view matrix, disagrees over most of the frame: the
G-buffer's normal is in view space as the program reads it. @2 rebuilds the normal from the depth
target (each axis the central difference of the texels beside the pixel where both lie in one plane
within 0.003 z, the R16F depth's steps, else the side nearer in depth; the G-buffer's where the two
disagree by more than about 70 degrees, a feature a texel thin) and reads every sample at the centre
of the texel whose depth it takes (@1 put a sample's sub-texel offset with its texel's depth, a
point off a slanted surface). Light lost to the occlusion on Chemical Plant (v0.11), stock -> @1 ->
@2 (AO off 0): `central_upper_045` 0.036 -> 0.077 -> 0.065, `central_shadow` 0.048 -> 0.067 -> 0.048,
`east_hall_000` 0.022 -> 0.030 -> 0.015, `east_hall_180` 0.046 -> 0.036 -> 0.022; Vostok (v0.21)
`in_12_wall` 0.037 -> 0.071 -> 0.057; School (v0.69)'s corridor 0.148 -> 0.070 -> 0.054, its grid 3.14
(3.07 off); native School's 0.082 -> 0.055 -> 0.038, grid 2.86 (2.84 off); Cologne (v0.69)'s shed
grass, mean green 0.69d 28.9, stock 29.0, @1 26.3, @2 28.6, off 41.4. The east hall's 0.209 and 0.117
of the first report are not the program's: in some runs of the same build (stock's too, and a build
whose program draws a constant) the hall's lit share that the occlusion multiplies changes, run to
run, and every program darkens it by about 0.2 and 0.11 (stock 0.202, @1 0.209, @2 0.197); the
numbers above are of runs without it. Vostok's poses also move by up to 0.02 from run to run.

In the game (headless captures, AO quality 1, @1): native School's corridor grid 8.51 -> 2.94 (2.84 with
the occlusion off), its darkening 0.082 -> 0.055; School (v0.69) 8.87 -> 3.08 (3.07 off), 0.148 -> 0.070;
School (v0.21) 3.43 (0.21's own program) -> 3.35 (3.20 off); Cologne (v0.69)'s floor 5.24 -> 0.91, the
floors clean, contact shade at the beams. Native School with its
ao_radius below 0 draws what the stock exe draws (mean difference 0.4 to 1.1 of 255 a frame, the
runs' own noise). Grass: 0.69d writes a blade's own normal into its G-buffer (g_stage_default.vs with
WORLD_POSITION) and its program has no material mask, so blades occlude one another in 0.69d too; the
contact program does the same (Cologne's shed grass, 14 % of its light). Rendering only: nothing a
match computes. Checked with `check_ao_contact_026g.py` (Unicorn; `tools/check ao-contact`) and the
captures. Not run in a game with a player.

The stage's first pass is drawn only for a frame that reads it (#3651). execute starts with
decode_position.ps (the stage's +18h effect) into `$user$frame_position_downsampled` (render target 1,
RGBA16F at half resolution; 0x17D92B..0x17D987), whatever runs after. Three techniques bind the
target, by name, as `t_frame_position_downsampled`: 0.26g's two SSAO techniques (0x1CE6F3, 0x1CE88C)
and the SSDO pass (0x1CEA3A); effect_compiler::set_texture (0x3D98B0) binds a texture only to a
program that declares it (use_texture 0x3E31E0, else it returns at 0x3D9A1B). The contact programs
declare `t_normal`, `t_position` (`$user$position`, full resolution), `t_random_rotates` and
`t_frame_depth_downsampled` (target 0, the depth downsample's; the same four in `ao-contact@4`'s
blobs), so techniques 2 and 3 bind no target 1. Neither do 0.26g's own techniques: the stock
ssao_hemisphere_optimized.ps and ssao_hemisphere_stable_radius.ps and the 0.21 lighting pack's copy
of the first declare the contact programs' four, so of the players' programs only ssdo.ps declares
the texture. No other code reads the target (every renderer_context::get_rt 0x11C1D0 and get_t
0x1392E0 call and every inline read of the target table, context +119Ch, has another index; the
name's fourth reference, rt_index_to_name 0x162567, names the target when it is made).
`ssao.decode_position` (0x17D92B) goes on to the depth downsample (0x17D987) unless
options::use_ssdo (0x3CD440: quality 3 with r_ssdo, the stage's own test at 0x17D9B6) is true, on
every map, one switched off (ao_radius below 0) too; with SSDO the pass is drawn as before. (#3651
scoped it to the contact program's maps, taking 0.26g's techniques for readers.) What the pass leaves
in the backend the downsample sets itself: its effect and its constant (a constant is written into
its own program's buffer, set_ps_constant 0x132A90), and fill_surface 0x11D950 sets the viewport and
the targets of each pass; the SSAO pass sets s_eye_ray_corner again (0x17DA9A). One full-screen pass
at half resolution less (0.05 ms of an 11.3 ms GPU frame, RTX 3060 Ti, 1080p High). The check runs the
step in both exes at each quality, with and without r_ssdo, on a map switched off and with a radius
that is no number. Not run in a game.

## A box moved by a transform without a branch per term (patch 235, unreleased)

aabb::modify (0xF1FD0) moves a bounding box by a 4x4 transform for every visible model (select_lod
0x16EF55), particle system, light, decal and probe every frame: the moved min corner, then for each
of the nine terms row.axis * size the sign picks whether it is added to the min or to the max,
nine branches whose way changes from model to model. It was 1.6 to 1.75 % of the main thread
(replay of live match 4424, 16 players, sampled in the game).

The patch (`box_transform_026g.asm`, a `code` hook of the Rust patch box_transform) replaces the
whole function with an axis a lane of SSE registers: the same products and sums in the same order
(the corner's sums are not the same order on x as on y and z, and stay so), each row's sum taken
for the min or the max by its sign bit, so every lane rounds as the scalar instruction does, also
with FTZ or DAZ set. With no NaN anywhere the operands' order inside a sum or product does not
change a bit; when an output is NaN (an input was: two NaN operands keep the first one's payload)
the box is left as it was and the game's own code makes it. The box is read a float a load, as the
game's: select_lod writes it with three 8-byte stores just before, and an 8-byte load across two
of them could not take its bytes from the store buffer and would wait for both stores.

Rendering only, the same bytes: no `simulation_changes.tsv` row. `check_box_transform_026g.py`
(Unicorn, both exes): 40000 cases, 0 differ; the rotations 3.1 M -> 1.9 M instructions. Natively on this machine, the exe's code mapped at its
addresses: 0 of 3 million cases differ; about 52 -> 19 cycles a call on rotated boxes copied as
select_lod copies them.

## The frustum test, four planes at a time (patch 220, unreleased)

cuboid::test_inexact (0xF2BC0) tests a box against the six planes of a frustum for every octree
node and model of the render's queries (select_models for the view, the shadow cascades, the rain
map; the particles): it calls aabb_plane::test (0x1073B0) on each plane, which picks the plane's
farthest and nearest box corners through a table of index triples (the plane's bits at +10h) and
compares their distances with 0. Both together were about 4 % of the main thread (replay of live
match 4424, 16 players, sampled in the game).

The patch (`frustum_test_026g.asm`, a `code` hook of the Rust patch frustum_test) replaces the
whole function: planes 0..3, then 4 and 5, in the lanes of SSE registers, each corner coordinate
picked by its bit, each distance the same products added in the same order (a lane rounds as the
scalar instruction does), the same ordered compare with 0. Outside when any far distance is below
0, else intersect when any near one is, else inside: the loop's verdict. A plane whose bits are 40h
or more (aabb_plane::normalize 0x1072E0 never writes one) goes to the game's own loop.

Rendering only, the same verdicts: no `simulation_changes.tsv` row. `check_frustum_test_026g.py`
(Unicorn, both exes): 25500 cases, 0 differ, 5.2 M -> 3.1 M instructions. Natively on this
machine, the exe's code mapped at its addresses: 0 of 4 million cases differ; about 85 -> 45
cycles a call on frusta and boxes around the eye.

Its AVX2 variant (`frustum_test_inexact_avx2`, patch 293's dispatch): all six planes in one pass in
the lanes of YMM registers, the same products and compares in every lane, VZEROUPPER before the
return. `check_simd_variants_026g.py` (native, Ryzen 9 5900X): 200000 cases, 0 differ in the verdict,
the memory and the registers the callers keep (MXCSR's sticky exception flags may differ, as the
baseline's already do against the game's loop: every exception is masked); about 73 -> 43 cycles a
call on frusta around the eye.

## The oxygen tank on at respawn (patch 252, unreleased)

The owner's ask of 2026-11-29: a tick in Settings that starts the oxygen tank at a respawn
(`../docs/notes/tank-autostart.md`, `../docs/notes/client_patch.md` 3.119).

- **The tick:** Settings, Gameplay, the left column's last row: "Start oxygen tank on respawn", off by
  default, `srp_tank_autostart on|off` in user.cfg (patch 83's settings).
- **The press:** at the input builder's end (`input_builder.end` 0x2421B0, chain order -2), the first
  input of each life of the local player (its spawn time, player+328h), with the tick on and an oxygen
  pack in the six quick slots that is off with air left, sets that slot's quick-use bit, as its key
  would, until his game shows the tank on. `game_world.deactivate` forgets the match.
- **Lockstep:** only the player's own input changes (a bit his key sets): no simulation change, no
  `simulation_changes.tsv` row; a rollback or a loaded world is the same life (the builder never runs in
  the simulation). Bots, replays and spectators: nothing.

Checked with `check_tank_autostart_026g.py` (Unicorn; `tools/check tank-autostart`) and the Settings'
Ruffle harness (`../scripts/hud-options/check.sh`). Not run in a game.

## srp's own player modifiers (patch 229, unreleased)

A bonus of srp's no longer needs a free one of the game's 68 player modifiers, all taken (`../docs/notes/srp-modifiers.md`).
`SrpModifier` names each (crouch-walk speed, the Artifact-master's artefact wear, the Force Protein's melee
knockback, body armour's blast protection), a key of an item config's `parameters` that modifications change as any bonus. One table owns
them: a row per armour piece or booster that carries one, its values read from its cooked config at its
constructor's entry (`srp.armour_made` 0x33EAA0, `srp.booster_made` 0x33F690), dropped at its destructor's
(`srp.armour_unmade` 0x33EFE0, `srp.booster_unmade` 0x33F850), counted for the kit the game links its nodes
into (`srp.armour_linked` 0x33F3B4, `srp.booster_linked` 0x33F9A4, in add_modifiers) until the game empties
that kit's lists (`srp.spawn_emptied` 0x2DACD7, `srp.load_emptied` 0x2DB753, `srp.reset_emptied` 0x2DBEEE,
`srp.kit_made` 0x2F7BE1, `srp.kit_copied` 0x284EF4: every writer of an empty list header). So a kit's value is
what its items give where and when the native lists are, through spawns, deaths, kit changes and world
loads, never stored in the world. Patches 228 (crouch), 109 (artefact wear) and 76 (knockback) read it, and
229 itself at `medical.hit` (0x2E50C7, order 3, after Blast Drill): an explosive hit's damage, before armour,
times max(0, 1 + the victim's blast protection; a blast's piercing is 1, so armour never cuts it); 37
is unused again and 29 the game's (a `next` row: the stamina boost read the protein's 15 there). Checked
with `check_srp_modifiers_026g.py` (Unicorn, both exes; `tools/check srp-modifiers`). Not run in a game.
## The model tree's frusta from flat arrays (patch 234, unreleased)

render::scene keeps its models' collision objects (model +118h) in a loose_oct_tree of 400h nodes
(+9B7664h). Every frame the view (select_models, and its moved-only query), the sun's cascades and
the other stages ask it for the objects in their frusta: cuboid_object::query walks the nodes,
testing each node's box and then each object's (cuboid::test_inexact, six aabb_plane::test), the
objects scattered in memory; renderer::render then walks every node once more to clear the moved
bytes (unmove_all).

The patch keeps a mirror of the tree's objects (`vostok/models_tree.rs`): each object's box as the
query tests it (centre +- extents of its own, 0x3C92C), four objects to a block of six float rows
(the boxes' min x, y, z and max x, y, z lane by lane), the type bits and the objects; 32 objects to
a group with the box around them; the objects' places by an open-addressed index of their
addresses. A copy of loose_oct_tree's vtable goes on the tree as the scene's constructor stores it
(`scene.models_tree_made` 0x14F95E, the tree still empty), so every change goes through it: insert
and move (the box after the game's own), erase, and move's own erase and insert when a box leaves
the tree's bounds. The two object queries (+14h a callback, +18h a vector) are the mirror's: a
group whose box is outside every plane's far corner is passed over, the rest tested a block at a
time, the distance ((nx x + nz z) + ny y) + d summed as aabb_plane::test sums it, packed (mulps,
addps, cmpltps: each lane rounds as the scalar instruction does). An object is found when no plane
has it outside, as the game decides for it; the octree also takes objects in a node it found
inside without testing them, and a box inside another never has its far corner farther out, so
the set is the same. Its order is the mirror's (space order, by the boxes' centres on a Morton
curve, made again when a quarter of the objects are new): the stages sort what they draw. A
callback query gathers 256 objects at a time and hands them out with the mirror's lock let go.
unmove_all clears the moved bytes from the mirror's list, the destructor lets the mirror go. The
triangle, box and ray queries stay the game's own walks of its nodes, which it keeps as before.

A frustum whose far corners are not the box's min and max by the normal's signs (normalize never
writes one), a tree whose room for objects ran out, or an object that is not a render model's
(whose cuboid_test is always true) gives the tree back to the game's methods, with a line in the
patches' log (as a tree the patch cannot take at its birth: four mirrored already, no room).

`SKHID_CULLING_CHECK=1` answers every objects query with the game's walk and compares the mirror's
answer, gathered in a list of its own, with it, a line per 2000 queries (and at once for a
difference) in the patches' log.

Rendering only: nothing a match computes. Checked with `check_model_culling_026g.py` (Unicorn, the
scene's own calls in both exes: 486 queries of three made-up scenes, 0 differ) and in a replay of
live match 4424 with the check on: 38000 queries over 6333 frames (about 740 objects in the tree,
six queries a frame), 7959004 objects found by both, none by one alone.

## The frame rate limit with DirectX 11 (patch 255, unreleased)

Players' ask, relayed by the owner 2026-11-29: the Graphics tab's frame rate limit with the default
DirectX 11 renderer too (`../docs/notes/dxvk-option.md`, "Frame rate limit").

- **The setting:** the Vulkan options' list moved to a row of the column under Vertical sync, the same
  `srp_dxvk_frame_limit` (Off, 60, 120, 144, 165, 240) in user.cfg: with DXVK given to DXVK at the start
  as before; without, held by this patch from the next frame after Apply.
- **The wait:** `render_output.present` (0x3CF8FF, chain order 4, after patches 83, 125 and 152), on the
  render's thread: `frame_limit::step` keeps the schedule (the next Present due one period after the
  last one's due moment; a Present late by under a period goes at once and keeps it, one later starts it
  again), `vostok::clock::Sleeper` waits: CreateWaitableTimerExW (high resolution) to 1 ms before, or
  Sleep after timeBeginPeriod(1) to 2 ms before, then QueryPerformanceCounter. The library rows: the
  imports WaitForSingleObject 0x8700A8 and SetWaitableTimer 0x8700C8; CreateWaitableTimerExW and
  timeBeginPeriod dynamic.
- Rendering only: nothing a match computes. Unit tests of the schedule (`cargo test -p patches
  frame_limit`). Not run on Windows.

## A replay's hidden controls (patch 257, unreleased)

update_ui (0x23B200) advances the replay movie (`replay_player.swf`, the hud's +14h, made only for
`-match_replay`) at each of its 25 Hz ticks, whether it is shown or not. The controls are hidden
until the hide-interface key shows them (`toggle_replay_ui`, show_replay_ui 0x23A9D0: the movie
shown or hidden, +2DDh), so a replay ran their ActionScript and display walk
for a picture nobody saw: 5.4 % of the simulation thread in a replay of live match 4424 (16
players), more than any other movie.

Patch 257 does for it what the game does for its cursor (+2DCh, advanced only while shown): at the
movie's advance (`update_ui.replay_advance`) a hidden movie is passed, and it falls behind the
match. Between two ticks (`update_ui.between_ticks`), controls shown while behind run the tick at
once, so the first frame they show is the present picture rather than the one of their last
advance (that tick is the hud's next one, come early). What the game tells the movie while it is
hidden (the position, the play state, patch 140's keys and places) it runs at once as before:
an Invoke does not wait for an advance.

Rendering only: nothing a match computes. A live match has no replay movie: no change.

## Quiet steps (patch 259, unreleased)

The boots' rolled quiet steps (1410-1414, 5 to 15 %: `srp_quiet_steps_modifier`, patch 229's table).
A point sound's distance is everything the sound thread makes of its place (notify_listener2's
|place - listener| at 0x5C438, then the spl curve's gain, the HDR loudness and the pan), and a step's
curve is its sound resource's, shared by every walker. So the patch moves the place: at `step.sound`
(0x248BEC, `push edx / mov edx,[eax+8] / call edx`, replayed) EDX, the ground ray's point that
emit_and_play_once (0x657C0) copies into its proxy, becomes a place on the line from this game's
listener through the step, 1 / (1 - q) times as far, for a walker (a foot's or a landing's player)
whose current kit sums q above 0. The player's own first-person steps are hud sounds and stay; the
decal and particles keep the point. Every game plays every walker's steps from his kit, so every
listener hears them 1 - q as far. Sound only: nothing a match computes.

## A player drawn before his first spawn (patch 261, unreleased)

`player::mt_draw` ticks a not alive player's animation player up to the player's time whenever its
tree's time is below it, and never tests the tree; `animation_player::tick` hands it to
`n_ary_tree::tick`, which reads it at once (0x3A19F9). A place's player that was never spawned has no
tree and the constructor's time -1, so a draw of one crashes the game (2026-11-22, revision 71: a
newcomer's place active at a draw before its first spawn, in Team Deathmatch). A lohook at the tick's
time read (`player_draw.dead_tick`, 0x24752B) skips the tick when there is no tree and logs the player
once (`draw_no_tree:` in srp_patches.log); the draw goes on, the match plays on
(`../docs/notes/client_patch.md` section 3.124). The draw alone: nothing a match computes changes.
Checked by `check_draw_no_tree_026g.py` (needs Unicorn).


## Projectile motion (patch 263, unreleased)

The two parabolic motion helpers at 0x32CB10 and 0x32C950 compute the same operations on
three separate components. Patch 263 runs them in SSE lanes, preserving each component's
operand order and rounding. The fourth lane repeats Z to preserve floating-point exception
flags. Both helpers keep their original near-vertical path. The velocity helper preserves XMM7,
which its caller uses for the remaining time after the end of the first motion segment. The
packed paths embed their float constants and preserve the original flags at return.

`tools/check bullet-motion` compares the two helpers and their trajectory callers in the stock
and built executables over 16,384 cases at each of two image bases, 0x10000 and 0x10010000.
Cases include overlapping output, page-ended gravity vectors, NaN payloads and all SSE rounding,
FTZ and DAZ modes. On a Ryzen 9 5900X, the stock step selector took 7.1% fewer TSC ticks
with the relocation-safe kernels over 930 captured bullet records.
In the native full-tick harness with a no-hit world and tracer rendering disabled, the same
inputs took 9.4% fewer ticks. The entire updated 140-byte bullet record matched in every
case. The game replay procedure and measurements are in [Bullet throughput](../docs/notes/bullet-throughput.md).

## Quantized mesh ray bounds (patch 262, unreleased)

A ray or convex cast through a triangle mesh first tests the node's quantized
box. When that test passes, Bullet expands both corners into floats and runs
its exact slab test. The simulation thread spent 384 of its sampled instruction
pointers in this walker in the three-minute m4424 replay with the optimized
broadphase. Of these, 154 fell in the corner expansion.

The code hook at 0xC3510 expands XYZ together with SSE2. It preserves each
axis's division, multiplication, addition and subtraction in stock order and
resumes at the stock slab test (0xC3676). The unused vector lane duplicates Z.
The original comparison, subtree skips, triangle callback and traversal order
remain in the engine. `check_mesh_ray_bounds_026g.py` compares the two boxes'
XYZ bits and live slab inputs with the original, including float edge cases,
four rounding modes and inputs at page boundaries.

In a native i386 benchmark of the whole walker on 24 shooting-range mesh assets,
3,072 constructed casts ran eight times per batch. On a Ryzen 9 5900X, median
time across 24 batches per build went from 79.82M to 50.89M TSC ticks (36.3%).
Every batch offered the same 75,368 triangle callbacks and order hash. These
timings cover the mesh query with a counting callback.

## Compound collision ray traversal (patch 264, unreleased)

A fired bullet reaches the compound DBVT walker at 0xA54A0 through
`bullet::check_collision` and `btCollisionWorld::rayTestSingle`. Each
nonempty compound ray used to allocate and clear 128 node pointers before
testing the root. The walker now keeps those 512 bytes in its own aligned
frame. Only pending nodes are read. A deeper walk spills onto the heap and
releases each replaced heap block. A leaf callback can start another walk
while the outer walk owns its pending nodes.

The original scalar hit tests, subtree order and child callback run in the
game. The cold final-release detour displaces an absolute free-counter operand
at 0xA58D2. The builder checks and removes its PE relocation. The detour
updates the counter relative to its instruction pointer when freeing a heap
block. `tools/check compound-ray-stack` checks ordered callbacks, nesting,
depths on both sides of the 128-pointer limit, multiple spills and the
cleanup at another image base.

In a native i386 benchmark, 11 fired-bullet rays and sampled boxes from the
game drove constructed trees. With a counting child callback and a 16-byte
aligned heap allocator, the median time for 2,200 queries fell by 69% on
one-node trees, 43% on 31-node trees and 7% on 1,023-node trees. All 16
batches per size and build had matching ordered callback hashes. The 67 live
samples in this walker with the fired-bullet return address on their stack
had at least 2,083,568 bytes of writable stack below ESP.

## Catch the Battery (patch 270, unreleased)

Mode 19: rule class 482, a native gather rule object of type 7 whose cook is a copy of the client
gather cook's (its own query makes the map's `victory_items_count` batteries; the project's spawners
and containers are skipped for it and the query finished at the second), holds the batteries, puts
them at the map's battery search spawners its config lists (`mode.catch_battery.spawners`, as the
native spawner puts its battery: `engine_create_rotation` 0x725E0 of the spawned item's rotation,
then its position), else at Free for all's points, returns one left lying 60 s at another point,
counts each place's held time and an
event 20 a 10 s held, and writes its state and the lying batteries' records after patch 142's spawn
history. A battery's statistics event with no battery rule counts nothing. A carrier is on every
minimap; the hud movie gets `root.catch_battery_update` (with each lying battery's ms until it returns,
at a change of its whole seconds and every 60 frames) and `root.catch_battery_held`. A take does not
tell its taker the battery modes' `st_bring_item_to_base` (`game_world_ui.bring_to_base`, 0x237866,
skipped while the rule plays). Patch 142 plays
the match's own sides by the options' tag 10. The design and what was built:
[Catch the Battery](../docs/notes/catch-the-battery.md), "The exe".

## Room acoustics (patch 269, unreleased)

The composite cook keeps the room tag on each item. Playback selects the emitter's
room for a positional sound and the listener's room for a HUD sound. The project
hooks load the map's sound zones and manage the listener's ambient bed. The room
tags, map data, and mixer behavior are documented in [Room acoustics](../docs/notes/room-acoustics.md).

## Wine WoW64 startup memory (patch 267, unreleased)

The 0.26g region filler checks the last 64 KiB of a reported free range
ending at 0xffff0000 before the arena allocator relies on it. Wine 11.23
can reject reservations touching that block. The client can then use the
rest of the range with its normal memory settings.
[Allocation trace and regression check](../docs/notes/startup_memory.md)

## Compound convex sweeps (patch 268)

The compound-shape specialization of Bullet's `btDbvt::collideTV` (0xA58F0)
starts with 64 pending-node pointers in its own aligned frame. The game
tests the query box, pushes the two children and invokes `VolumeTester::Process`
in their original order. Popping a node makes one slot available, so only
the second child can require growth. The game copies the pending nodes and
takes ownership of the larger heap block. The two cleanup hooks distinguish
the frame array by its address, including when a callback starts another sweep.
The final detour displaces the relocation at 0xA5AEC.

`tools/check compound-sweep-stack` runs the original and linked walker on the
same trees. It checks ordered callbacks, register and stack restoration,
allocation counters, nested sweeps, repeated growth and rebased cleanup.

## An aim held into a round-by-round reload (patch 272, unreleased)

A pump or bolt gun aimed when its magazine ran dry loaded one round and stopped: its reload ends once a
round is in when the input aims, and a held (or toggled) aim still aims. The player's own game leaves the
aim out of its input while his gun is in that reload and the aim has been on since the reload began; a
new press ends the reload as before, and a held aim aims again when it is over. Only his input changes:
no simulation change, no `simulation_changes.tsv` row ([3.125](../docs/notes/client_patch.md)).

## Borderless fullscreen (patch 275, unreleased)

Players' reports: Alt+Tab out of the fullscreen loses the mouse, leaves the taskbar over the game, breaks
stream capture; a window is slower. The Graphics tab's "Borderless" on Fullscreen's row (`srp_borderless`,
off by default, read once at the start, "Applies after restart."): with Fullscreen ticked the game is a
window without a frame over its monitor, never DXGI's exclusive fullscreen; Alt+Tab is a plain change of
window. With Windows' own DXGI its swap chain is the flip model (FLIP_DISCARD, two buffers, tearing allowed
with vsync off); under DXVK, or refused, the engine's own. The back buffer keeps the chosen resolution,
stretched over the monitor. Borderless unticked, nothing changes. No simulation change
([3.126](../docs/notes/client_patch.md), `../docs/notes/borderless.md`).

## An item's form switched from the lobby movie (patch 276, unreleased)

The Keeper helmet's Close visor / Open visor in the lobby (`../docs/notes/visor-switch.md`) calls
`srp_switch_form(item)`. Patch 276 takes that call at the start of lobby_menu::scaleform_callback,
after patch 207 on the same site, and sends the lobby srp's own request `46 0B <u32 item>`, written
as the game's lobby senders write theirs (new_packet, the field writers, enqueue). The server swaps
the item's form and sends the account back; the patch changes nothing in the client's inventory.

Nothing is sent unless the call has exactly one whole-number argument, the item is in the account's
inventory and the lobby connection is up (a line in the patches' log). Nothing a match computes.
Built, no check yet, not played. The addresses: `../docs/notes/client_patch.md` 3.127.

## An item or a loadout named from the lobby movie (patch 312)

An owned weapon's or armour's tile has the profiles' rename icon at the right end of its name bar,
and each row of the loadout list one after its name (`../docs/notes/item-names.md`); the rename
window's Accept calls `srp_rename_item(item, name)` or `srp_rename_loadout(loadout, name)`. Patch
312 takes those calls on patch 207's site, after patches 207, 276 and 294, and sends the lobby srp's
own request `46 0C <u32 item> <u8 length> <name>` or `46 0D <u32 loadout> <u8 length> <name>`,
written as patch 276 writes `46 0B` (one sender for all three). The server names the item or
loadout and answers with the account's names, which the movie shows; the patch changes nothing in
the client.

Nothing is sent unless the call has an item id (an item of the account's inventory) or a loadout
(1 to 5) and a string of 63 bytes at most, and the lobby connection is up (a line in the patches'
log). Nothing a match computes. The weapons' rename shipped in revision 88; the armour's and the
loadouts' (`46 0D`, 2026-12-07) are built, crate tests; not played. The addresses:
`../docs/notes/client_patch.md` 3.136.

## A buffer's bytes into the geometry pool (patch 277, unreleased)

Every static vertex and index buffer lives in a range of a chunk of the render's geometry pools
(patch 164's section). To put a new buffer's bytes there, hw_buffer_pool_chunk::allocate_range
(0x3D3D60) copied the whole chunk, 4 MiB of vertices or 1 MiB of indices, into the pool's staging
buffer, mapped that for writing, which waits until the GPU has done everything queued before it,
wrote the bytes at the range and copied the whole chunk back. A model's surfaces make about two
such buffers each (the match load: 3 138 for 1 523 surfaces), each waiting for the GPU on the thread
that cooks the model; a player who joins a match brings his kit's models.

Patch 277 puts the bytes in with one UpdateSubresource of the chunk's buffer over the range (a
buffer of usage DEFAULT, no staging, no wait), at the same place, under the pool's lock, and marks
the chunk changed as the game did. The pools, their ranges and what is drawn are the same; nothing
a match computes. Measured headless (the owner's match 605e0fba replayed, a local timing diagnostic
not shipped): the match load's 320 render_model_cook::finish_model_creation calls took 1720 ms, 1190 ms of
it the pool's copies; with the patch 490 ms, the copies 5 ms. The addresses:
`../docs/notes/client_patch.md` 3.128.

## A resync's world carries its replay (patch 278, unreleased)

A game resynced while it plays got the others' inputs and the roster changes since its snapshot as
messages, and its world only once all were acked: a relay of them that came after the load would be
moved by the game (`../docs/notes/match.md` 5.1), and the match's messages are not ordered. That
cost a round trip before every resync world (median 245 ms on the slow line of 2026-12-02, whose
worlds were acked 1.5 to 1.8 s after their snapshot and so played wrong). Now the server puts them
after the world's effects, in the same 0xE8 (`srp_validate::carried`: "SRPR", a count, each message's
id and payload), to a game that says 0x08 in its 0xD8, and sends the world as soon as the game's
time is answered.

The game reads a world from its front and stops after the effects
(`game_state_history_item::deserialize` 0x324D80 never reads the reader's end; re-kit abi_inputs,
0x27BFF0 at 0x27C0D9), so the bytes after it are left alone by the native load. Patch 87 parses them
with the world (`srp_validate::world::sent_frame`), each message with the dispatch's own check;
none in a first world, no leave of the game's own place. Patch 87 then hands them to patch 278, which
gives each to the handler the dispatch would
(`receive_player_input` 0x27C280, `receive_profile_input` 0x27C980, `process_player_entered_match`
0x27C5F0 through engine rows; `process_player_left_match` 0x27C690, which leaves by tail jumps, by hand) through a reader of ours at its
payload, against the clock this sync's 0xE5 set, and ends the packet's reader of a raw world at the
world (the native load then reads it to its end, as before). The input lists and events outlive the
load (mode 1), so its catch-up plays them; a late copy of a relay is a duplicate by time. A world
that patch 87 refuses feeds nothing; a stale generation never reaches the sites (0x27C02E).
Patch 278 also keeps the newest 0xE5 generation the game took (`set_time.generation`, 0x27B59E) and
skips a world older than it before patch 87 (order 1): the 0xE5 does not store its generation, so
after a sync done again the older world could still load and the newer one's replay be moved.

Nothing a match computes: the same inputs reach the game at the same ticks, by another carrier.
Built, no check yet, not played.

## The lobby movie given one item, and the lobby's movie calls timed (patch 294, unreleased)

lobby_client::process_succeeded_inventory_action (0x275520) gives the lobby movie the whole
inventory after `83 46 07` (a modification's offer), `83 46 08` (a modification chosen) and
`83 46 09` (an upgrade). It calls fill_inventory_contents (0x288520), which builds an object for
every item (0x287E30, with each item's modifications, `item_roll.describe` included) and calls
root.setup_inventory_data. Each of these answers changes one item or none. The owner felt this as
"1-2 frame freezes" at a Change and at an upgrade (`../docs/notes/lobby-prediction.md`, "One item,
one item's work").

- `lobby_inventory.offer_sent` (0x2758C2, `sent` 0x2758D4): nothing is given. The case only writes
  the item's reroll_time, which srp keeps at 0 and the movie does not show.
- `lobby_inventory.choice_sent` (0x2759CD, `sent` 0x2759DF, before update_player_items_weight): the
  chosen item alone goes through the game's own update_inventory_item (0x287CC0, the call `83 46 01`
  makes; ESI the record, the menu, is_attached_to; `ret 8`), with is_attached_to 0. This happens
  only when fill_inventory_contents would give the item 0 too:
  - the item is in the inventory;
  - no item's upgrade records hold it (fill's pairs, 0x2885C9);
  - no weapon kit names its dict id (patch 48's pairs, `weapon_kit.attached_pair`).

  Otherwise the whole inventory goes, as before.
- `lobby_inventory.upgrade_sent` (0x275C18, `sent` 0x275C2A, ESI kept for 0x29F770): nothing is
  given when the movie showed the upgrade's result at once. srp follows every upgrade with the
  account's push (`89`: the item, and the donor gone), and the exe gives that to the movie whole.
  When the movie could not work the result out (no roll row or kinds for the item), it gets the
  whole inventory here, as the stock game gives it. The movie says which: `craft_item`'s fourth
  argument, 1 for shown, read at `lobby.callback` (order 3); the native handler (0x29FFA0) reads
  only the first three. A 09 with no upgrade asked since the last one also gets the whole
  inventory.

Nothing else reads what fill_inventory_contents builds. Its lobby_menu_logic event
`inventory_content_filled` (0x2812E0, index 63 of 0x9C56C8) has one handler, the tutorial's
"choose weapon" state (0x2A4654), and srp has no tutorial. The game's own inventory is written
before the call.

**The timing** (`SKHID_LOBBY_TIMING=on`, read once at `memory.arenas_ready`; off, the exe keeps the
game's bytes at its six sites). The sites are written on demand, as patch 127's are, at the start,
where only the main thread runs (`vostok::memory_profile::at_start`):
- `lobby_timing.fill_start` (0x288520) marks the lobby's thread and the build's start;
- `lobby_timing.invoke_start` (0x511600) and `lobby_timing.invoke_end` (0x511668) bracket
  Movie::Invoke, whose movie handler runs inside;
- `lobby_timing.advance` (0x220AF4): lobby_menu::update_ui at the lobby movie's Advance
  (Scaleform::GFx::MovieImpl::Advance 0x51F1C0, at most once in 16 ms), in which the movie runs its
  input handlers (a click's), its timers and its components' drawing;
- `lobby_timing.frame` (0x21D665): the lobby's tick past update_ui, a frame's end;
- `lobby_timing.called` (0x2AF96B): GFx's external interface handler with the game's callback back.
  The movie's call starts at `lobby.callback` (the patch's hook there, always written).

Each lobby-thread call to root.setup_inventory_data or root.update_inventory_item is logged to
`srp_patches.log` (`srp: lobby timing: <method> <ms> ms in the movie[, its objects built in <ms>
ms before]`), and so are root.fill_player_profile_items and root.ranking_set_data (an answer of the
server's is seen by them: the kit given, and srp's rows, a mark's answer and the presets' list),
any other movie call of 1 ms or more, and a call of the movie to the exe of 1 ms or more
(`<method> <ms> ms in the exe (the movie's call)`).

A frame's work for the movie is summed by whose code runs, each scope's own time (a call nested in
another is not counted twice): `srp: lobby timing: movie frame <ms> ms: its advance <ms> ms, calls
into it <ms> ms, the exe at its calls <ms> ms`. The line is written for a frame with a click, with a
call's line, with 5 ms of such work or of 20 ms or more in all (1.5 refreshes at 75 Hz). A click is
the movie's mark (`request_players_range` at `LocalPlayerProfile.ACTION_MARK`, sent after a request
it showed at once): its frame's line ends `, a click: <n> so far, <m> frames of 20 ms or more
within 1 s of one`.

Check: `check_lobby_inventory_026g.py` (`lobby-inventory-native`). It covers the three answers, the
choice's fallbacks (an attached item, an item a kit names, an unknown item) with the registers the
case reads after, and 09 after a shown, an unshown or no upgrade. It also runs the timing switched
on, through patch 127's start harness: the sites written, a fill and its movie call timed into
one log line, and a frame with the movie's advance and its mark in it: the call's line and the
frame's.

## The TAA's input drawn directly (patch 291, unreleased)

With temporal anti-aliasing, stage_postprocess::execute draws the frame into $user$present (the
copy_rewrite pass: copy_image.ps, the gamma encode, alpha 1), copies $user$present whole into
$user$albedo (CopyResource at 0x1B2EAE), and the TAA reads $user$albedo and draws over
$user$present. Both targets are 1920 x 1080 R8G8B8A8_UNORM at the screen's size, so the pass can
draw into $user$albedo itself and the copy go: one full-screen copy a frame
(`../docs/notes/renderer-026g.md` 10.1).

Patch 291 hooks the pass's choice of target (`postprocess.rewrite_target` 0x1B2E3E: ECX 0Dh for
get_rt, `chosen` 0x1B2E43) and the copy (`postprocess.taa_input_copy` 0x1B2E6C, `skipped` 0x1B2EC2,
the TAA's apply). The first decides for the frame and the second follows it.

The TAA writes $user$present's colour only (write mask RGB), so the alpha it leaves there is the
one it found: 1 after the copy_rewrite pass, the frame before's after the direct pass. The patch
draws direct only in a frame whose last pass runs (the test at 0x1B333F: the environment's byte
+208h, or +214h or +224h from post-process quality 1): that pass copies $user$albedo, whose alpha is
the copy_rewrite pass's 1 (the aberration writes colour only), whole into $user$present before the
frame is shown. In between nothing turns $user$present's alpha into a colour: the motion blur's
apply blends by its own alpha (SRC_ALPHA / INV_SRC_ALPHA, alpha ONE / ZERO), the downsample's
alpha is read by no later program, the aberration reads colour only. So every pixel shown is the
one the game drew.

Measured (match 4424 replayed at 1920 x 1080, high settings, RTX 3060 Ti under DXVK; the d3d11
proxy's timestamps, `private/perf-gpu-1204/`): the copy costs 0.043 ms a frame (median of its own
segment); the same commands made on alternate frames by the proxy take 0.050 +- 0.018 ms off the
post-process (1594 frame pairs). Checked in that replay with the patched exe (the proxy's
SKHID_GPUT_VERIFY=5, 200 s): in all 2521 frames the pass went direct; in each, the same draw into a
scratch target like $user$present gave $user$albedo's bytes (2520 of 2520 compared), and
$user$present's alpha before the TAA was 255 at every pixel (2521 of 2521).

Rendering only: nothing a match computes.

## The temporal anti-aliasing accumulates (patch 347, unreleased)

The owner, 2026-12-09: "the antialiasing we made made the picture very unstable"; he plays with it
off, and thin distant things (the far stairs' handrails) flicker as he moves. The stock 2xTAA jitters
the projection a quarter pixel each way on alternate frames and keeps the frame's raw input as the
next frame's history (CopyResource of $user$albedo into the history target at 0x1B2F85), so a resolve
has two samples of a pixel at most: wherever it cannot trust the other one (anything moving), a pixel
is one jitter sample, a quarter pixel one way and then the other.

Patch 347 makes it accumulate, with the resolve `temporal-aa@5` (`../shaders/taa_pack.py`):

- `postprocess.history_source` (0x1B2F4A, `mov ecx,0Dh` for get_t, exit `chosen` 0x1B2F4F): the
  history's copy is taken from $user$present (34h), the resolve's picture, right after the resolve
  and before the motion blur and the last pass draw over it. Same size and format (R8G8B8A8), no new
  target: no memory.
- `taa.jitter_offsets` (0x1BE560, push_jittering after it chose its pair, before it reads it through
  EAX): both pairs on its frame get this frame's place, the next of the Halton (2, 3) sequence's
  first eight less a half (`PLACES`), so eight frames sample a still pixel evenly over its area.
- `postprocess.taa_frame_index` (0x1B2F19, ECX before `mov [esp+34h],ecx`): the TAA's `frame_index`
  constant (stock: the frame's parity) is the place's number, from which `@5` knows where this
  frame sampled each pixel. Shown in a capture (2026-12-10, a debug build of `@5` drawing
  `frame_index` and its projection's third column into a corner): the number is the place the
  burst's log has for that frame, and the projection's offset is the same place.

All three sites are on temporal anti-aliasing's path alone (push_jittering's jittered branch runs
only with r_antialiasing_method 2, 0x13D388; the two others are inside stage_postprocess's TAA
branch, [esp+13h]): with anti-aliasing off or FXAA nothing changes. `@4` and the stock resolve must
not run with this patch (they would take their own output as the other jitter sample): the patch and
`temporal-aa@5` ship in one release. Rendering only: nothing a match computes.

## Grass culling to its callers' distance (patch 307, unreleased)

The grass costs the render thread about 0.7 ms a frame (15 % of it in a replay of a 14-place Fire
Station match, `private/perf-render-1204/`), half of it walks of grass_world's patches tree
(+1C0h, a loose_oct_tree of the patches' collision objects, 16 m cells):

- **process_culling** (0x160470, every frame) asks the tree for the camera's frustum, out to its
  far plane, then touches every patch it got (each 40BCh bytes, its box at +60h) to drop those
  whose box center is past 100 m (High 150 m, Maximum none: the detail patch's
  `detail_grass_distance`), sets the LODs of the rest and sorts them (patch 146's comparator).
- **grass_world::render's shadow pass** (0x16078E, from stage_shadow_direct::render_grass
  0x175742, for cascades 0 and 1 each frame) asks the tree for the cascade's frustum (the context's
  view-projection, set to the cascade's by set_v/set_p 0x14A240/0x14A6F0), drops what is outside the
  camera's frustum (its argument; the predicate 0x1606A0), sorts the rest by the squared distance
  of each patch's origin (+4084h) to the viewer (std::sort of pairs, 0x1611E0, not stable) and calls
  grass_patch::render (0x1CC980) on every one, which draws only a patch whose box center is within
  the draw distance render_grass gives (25 m; High 37.5 m, Maximum 10^6 m: `detail_grass_shadow_distance`)
  and before that selects its LOD with two reference-count atomics.

Both walks visit the nodes and test the objects to the frusta's ends; the callers then drop all but
the near patches. Patch 307 has the tree's frustum query (its vtable's +18h, a copy on the tree from
grass_world::grass_world's store, `grass_world.tree_made` 0x15F95F) walk as cuboid_object::query
(0x3C7E0) and add_objects (0x3C690) do, the same box tests through the game's own test_inexact and
the objects' own cuboid_test, but not into a node or to an object whose box is farther from the
caller's point than its distance and 2 m: the site right before each query (`grass_culling.query`
0x16051A: the context's eye and `detail_grass_kept_squared`, `detail_026g.c`; `grass_shadow.query`
0x1607F2: the viewer and draw distance) arms it, and the query's frustum must be the one the site saw.
A query whose reach covers the tree's whole root box (Maximum: process_culling's +inf and the shadow
pass's 10^6 m; or a small tree) is the game's own walk, decided before walking: such a walk would
leave nothing out.

Why the callers keep the same patches in the same order:

- the walk is a depth-first walk in a fixed order (a node's children 0..7, then its objects), so the
  objects of a smaller walk come in the full walk's order;
- an object's box is inside its node's (loose_oct_tree::insert 0x39A50 sends an object down only
  when it does not cross the node's center planes; the root grows to hold every object), and a
  patch's collision box is around its origin, the patch's box center moved by -0.25 to -0.15 m on
  each axis (grass_patch::init_collision 0x1CC150..0x1CC229): a node or object left out holds only
  patches whose box center is past the distance, which the caller drops;
- process_culling drops before it sorts: its list is the same list;
- the shadow pass sorts fewer patches; a sort orders patches of distinct keys one way only, so the
  near ones come in the full sort's order. When any two patches the walk gave share a key (or one has
  no patch, or there are over 1024) the query is the game's own, walked a second time; ties are rare
  (none in the replay below) and Normal's 25 m and High's 37.5 m give far fewer than 1024 patches.
  The far patches it no longer gets
  were given to grass_patch::render, which returned before drawing, the LOD's reference counts back
  where they were.

Two things differ, neither drawn: the query's result byte (true when it found any; neither caller
reads it) and the engine statistics' count of patches the shadow pass dropped outside the camera's
frustum (+4330h, counted of what the walk gave).

`SKHID_GRASS_CHECK=1` answers every armed query with the game's walk and compares the walk's answer
with it, by what the caller keeps (the patch's box center within the distance, as the caller tests
it), a line per 2000 queries (and at once for a difference) in the patches' log.

Rendering only: nothing a match computes. Checked with `check_grass_culling_026g.py` (Unicorn:
process_culling and the shadow pass run whole on made-up grass fields in the build with the
patch's methods on the tree and without, at Normal, High and Maximum, and against the original exe:
the visible lists and their LODs byte for byte, the drawing grass_patch::render calls with every
argument in order, ours a subsequence of the game's; a tie of shadow keys, and Maximum's 10^6 m shadow
distance (the game's walk once: 1161551 instructions against its 1157871), give every call the
game's). In a replay of a live 14-place Fire Station match (rev82, `replay-1363e385`) with the
check on: 26000 queries over about 8700 frames (a third process_culling's, two thirds the shadow
pass's), the game's walk gave 8396536 objects, ours 3578757, the callers kept 2902832 of each, none
differing; no two patches the walk gave shared a shadow key; an object's box center was at most
249 mm from its patch's. Timed in that replay, frames taking turns between the game's walk and ours (a
local bench, the TSC from each query's site to its caller's end, 4000 frames each, median of the
calls): process_culling 1155 to 663 thousand cycles (0.31 to 0.18 ms at 3.69 GHz), the shadow pass
434 to 368 thousand a cascade (0.118 to 0.100 ms, two a frame): about 0.17 ms a frame of the render
thread's 4.7.

## The performance readout (patch 285, unreleased)

Players report frame-rate drops; the owner wants them able to tell what causes them
(`../docs/notes/perf-readout.md`). Settings, Graphics, "Performance readout" (a row of the right column under the quality rows, whose step is 28 now) (`srp_perf_readout`,
off by default): each second the match hud shows the frame rate, the frame time, the worst frame,
the render and game threads' busy shares, the render thread's wait for the GPU, the video memory used
of Windows' budget and the limit in words; then the worst second of the last minute in the same words
and a graph of the minute (a bar a second, the hud's drawing).

- **Render thread** (`render_output.present`, chain order 5, after patch 255's wait and patch 152's
  screenshot): a frame counted (not one patch 152 saved a picture in: left out with its time), its
  Present's moment kept, the sync interval read (`res_render_output.sync_interval`, +E8h); at the first
  Present a second after the last close, the second closes: GetThreadTimes of the logic thread
  (OpenThread by the id it gives), IDXGIAdapter3 of the swap chain's adapter and whether its factory is
  DXVK's (found once, kept), the readout made and handed over (`vostok::Lock`).
- **In Present** (`renderer.presented`, 0x13DD4B, `cmp eax,887A0005h` after the call 0x13DD46): the time
  from the Present's moment: the vertical sync, a frame limit outside the game, under DXVK the GPU too.
- **The wait for the GPU** (`renderer.frame_synced`, 0x13DE5F, `fld dword [ebx+2E8h]`, the join of
  r_gpu_sync's on and off paths): the time from Present's return: the engine's wait for the last
  frame's event query (event_query::wait 0x3CF4B0 at 0x13DE1F: GetData, then SwitchToThread and, when
  that ran nothing, Sleep(0), in get_query_data 0x3BB400; r_gpu_sync's byte 0xA71BF7, 1 by default).
- **The render thread's share** is the second less the two waits and patch 255's (`frame_limit::waited`),
  by the clock: its CPU time cannot say it, the waits spin, yield and block by turns.
- **Logic thread** (`player_icons.update_start`, order 9, every match frame): its id given once, the
  hud told each new readout (`root.srp_perf_readout(fps, frame tenths of a ms, worst ms, render %,
  game %, GPU wait %, limit[, video memory MiB, budget MiB])`; every second still kept, up to 8, after a
  stall), or nothing (hide) when the setting goes off. A drop (a worst frame at least twice the last 60
  seconds' median and 8 ms over it) goes to `srp_patches.log` at once.
- The limit: the frame rate within 5 % of the running frame rate limit; else video memory at 95 % of a
  measured budget; else the most over its threshold of the GPU wait (30 %), the time in Present (30 %:
  under DXVK "GPU or vertical sync", with the game's vsync "vertical sync", else "a frame limit or vsync
  outside the game"), the game thread (85 %) and the render thread (85 %); else none.

Nothing a match computes. Not run on Windows, not played.

## Newer instructions where the processor has them (patch 293, unreleased)

The arena is built for SSE2 (`target-cpu=pentium4`, `link_026g.py`), which every processor that runs
the game has. The players' processors have more (the brand strings of the per-PC report, patch 227,
for the 250 accounts seen from its release to 2026-12-05; an account counts by its oldest processor):

| Instruction set | Accounts that have it |
|---|---|
| SSE3 | 100 % |
| SSSE3, SSE4.1 | 99.6 % (an AMD Phenom II lacks both) |
| SSE4.2, AVX | 98.4 % |
| POPCNT | 98.8 % |
| FMA, BMI1 | 96.8 % |
| AVX2, BMI2 | 96.0 % (Intel from Haswell, AMD from Zen; also missing: Core 2 and Xeon 54xx, Sandy and Ivy Bridge, FX-8350) |

Two engineering-sample processors with no model name are left out of the shares.

**How a variant is chosen.** A `code` hook's TOML may name `variants = { avx2 = "<symbol>" }` (or
`sse41`), symbols of the same source that take what the baseline takes and leave what it leaves.
The build writes the jump to the baseline as before; `hooks_026g.py` lists each variant with its
site, baseline and level (`simd_variants()`), and `vostok::cpu::start`, at the process's start
(`memory.arenas_ready`, where only the main thread runs the game's code: the same proof as patch
127's), points each site at the best variant the level allows, once. Nothing is tested per call,
and a variant is reached only through that jump:

- CPUID's leaf 7 is read only when leaf 0 says it exists;
- AVX2 needs AVX, AVX2, BMI1, BMI2, SSE4.2, POPCNT and the OS saving the YMM registers: XGETBV
  (run only when CPUID's OSXSAVE says the OS enabled it) must show the SSE and AVX states in XCR0.
  A hypervisor or an OS that does not save them leaves the game at SSE4.1. Wine runs CPUID and
  XGETBV natively (the Linux kernel's answer);
- a site whose jump is not the build's is left as it is (a log line).

The level and what was found are one line of `srp_patches.log`. `SKHID_SIMD=sse2` keeps every
baseline (and the CRC's sliced way), `SKHID_SIMD=sse4.1` caps there, for tests.

**AVX in a 32-bit game.** Eight YMM registers only; Windows saves their upper halves at a thread
switch for a 32-bit process too (XCR0's AVX state, which the check reads). The game's own code is
x87 and SSE: a variant ends with VZEROUPPER, else the game's next SSE instructions pay a transition
(older Intel) or a false dependency on the upper halves (Skylake on). The generated hook entries save
the SSE state with FXSAVE, which does not save the upper halves: nothing of the game's lives there.

**Exactness.** Integer, bitwise and IEEE add, subtract, multiply, divide, square root and compares
give the same bits at any width, so a variant made of them gives the baseline's answer;
`check_simd_variants_026g.py` (the `simd-variants` check) proves it natively on the build machine's
processor, every variant it can run against its baseline on the same inputs at the same addresses
(the arena mapped at its own address, the game addresses it may leave by stubbed), and fails for a
variant that processor cannot run. FMA and the reciprocal approximations round otherwise: never in
code a match computes.

Its arena room: about 2.2 KB for the dispatch and its log line.

## Forced rollbacks in a replay (patch 292, unreleased)

A diagnostic, never players': off by default, its replay hooks (`replay.read_until`,
`replay.seek_due`, `replay.move_to_cursor`) are installed on demand: written at the process's start
(`memory.arenas_ready`, as patch 127's) only when the switch is set, else the exe keeps the game's
bytes there. With
`SKHID_FORCED_ROLLBACK=<ms>` (50 to 400; 0: none forced, key frames still taken, the plain run to compare with), each frame of a replay reads the replay's records only up
to a depth below the game's own bound, drawn anew each frame in 50..=ms (`replay.read_until`
0x1EDF11, read_replay_to's `(frame time / 50 + 1) * 50`). The later records are applied a frame
later, in the past, through the game's own late-input path (change_input → insert_impl 0x2D1100
lowers the valid mark, game_world_core::move loads the kept world before it at 0x2D2FF0 and plays
the ticks again), as late inputs in a live match. A tick's world, once all its inputs are in, must be
the plain replay's: compare the last `-dump_hashes` line of each tick with a plain run's. What
state outside the world breaks across a rollback then shows as a difference or a crash
(`../docs/notes/side-state.md`). With the switch on, a key frame a long frame stepped past is taken
at the next frame (`replay.seek_due` 0x218C54: the game seeks only when the frame's
`(clock / 50 + 1) * 50` equals the key frame's time, and gives a missed one up 10 s later), so a
rolled-back replay keeps to the recording's match. Nothing a match computes.

## The count of world loads side state reads (patch 295, unreleased)

`vostok::side` (`../docs/notes/side-state.md`): a patch value a match depends on lives in one of
its homes (`PlayerRecords`: in the world, per player; `FromWorld`: derived from the world at the
load's end, `keeper.world_loaded`, alone; `ByTick`: by match time, sized to the history). Each records the generation it was written in
and takes a value written before the latest load as gone when read, so no patch keeps a load hook of
its own for that. Patch 295 is the count: the first handler of `sync.world_load` (0x2D2770's entry)
bumps it, and a load that is not this game's own history (a frame's, a rollback's, a history load's,
which puts the newest state back after it) starts another timeline: a server world, a replay's key
frame, a caller not known. artefact_skills' Spring movement samples
(patch 109) are the first `PlayerRecords`; their own world-load hook is gone. Nothing a match
computes.

## The lobby's character draws the kit shown (patch 300; revision 85 shipped its first form)

The stock lobby makes its character's player again for every kit the server sends: setup_profile
(0x284B10) asks for a whole new player (query class 54h: config, inventory, the combined skin of
every piece and the head), and on_player_ready (0x284F20) takes the shown player out and spawns
the new one, whose animation player starts its idle from nothing. Patch 300 gives the character
one owner (`lobby_dress.rs`: a state and one transition; `../docs/notes/lobby-dress.md`, the
design `../docs/notes/lobby-view.md`):

- `lobby.callback` (order 4): the lobby movie's `srp_shown_kit(kit id, slot, item id, ...)` is the
  kit its paper doll shows (the server's kit with every guess still waiting). It is the
  character's target, each item's look (dict id, upgrade records) the account's own record's.
- `lobby_dress.setup` (0x284B28, setup_profile before it writes anything; `skipped` 0x284CF8): for
  the lobby's own character with no upgrade window, the account's kit is the target while the
  movie has shown nothing of that kit, and setup_profile returns: no copy written, no player
  asked for. An upgrade window's call (the character's +D515h) and the patch's own go on; a
  window that asks for what is shown has the shown copy made its kit, so the game's early return
  makes nothing.
- `lobby_dress.frame` (0x2849F0, lobby_character::update's start, before the player's bones are
  made): what the target needs is done. The same weapon in the hands (slot 7's, else slot 10's)
  and another look (the armour, slots 0..6, and the account's face): its combined skin alone is
  asked for (class 55h `combined_skin` 0x9FD4D8, user data vtable 0x9FD7F4, its type 0x205BF0)
  from a profile of ours that lives until the query's end; a skin that ended is kept (320 looks, each by a 64-bit key of what it is made of)
  and the kept skin of the target goes on the shown player: its model leaves the scene
  (remove_models_from_scene 0x1F24C0, remove_model_material 0x25140) and the skin enters
  (scene_renderer::add_model 0x21CD0, append_model_material 0x24FE0 for both passes), as
  player::add_model does; the skin taken off is kept in its place. The player, its animation
  player and its weapon are not touched. The skin put on counts as seen (its render instance's
  +110h all ones until the renderer's first look, 0x1B6ABB): player::mt_draw makes no bones for a
  model the renderer did not see in its last frame (0x247513, 0x24757C), and a kept skin was
  last seen when it was last worn, so it was drawn a frame or two in the pose it was left in. Another weapon in the hands, or no player: the game's own
  setup_profile is called once with a profile of ours.
- **Looks made ahead.** `lobby.callback` also takes the movie's `srp_near_items(slot, item id,
  ...)`: the armour pieces the player is near (the piece under the pointer, the tiles in view,
  the list shown; `InventoryList.tellNear`). While the target is shown and no cook runs, the
  frame asks for the skin of the kit shown with the nearest such piece on whose look is neither
  shown nor kept, and keeps it (a kept place that is free, or holds a look the player is no
  longer near). A kept skin that was never drawn is **parked**: added to the lobby's scene at
  the shown player's transform (add_model) with every surface hidden from every view
  (scene_renderer::set_model_visible 0x253E0 for the surface ids 0..15, views 0: a surface's
  +44h, which skeleton_render_model_instance::get_surfaces 0x15A450 tests against a view's
  mask). The scene's texture streaming does not ask what is seen (update_wanted_mips 0x1C2120
  takes the most any instance of a texture asks by its distance and size, 0x1C8640), so the
  parked skin's textures are loaded to the size the shown player's have. One skin a frame is
  parked, and only while every pool of large streamed textures (a slot of 512 KiB or more) has
  six slots free, or half its own when it has fewer than twelve: a parked look takes free slots
  of the engine's table and makes patch 182 grow no large pool. A click on that piece
  finds its look kept: the skin leaves the scene, is seen in every view again (views 3, a new
  instance's own, assign_original 0x15A3B9) and goes on the shown player in the click's frame,
  its textures loaded. A parked skin is taken out of the scene before it is let go (a match, the
  unload, a look that makes room). The looks are let go when a match is connected to
  (`unplayed.connect`, order 2: the lobby is hidden only when the match's load is over), and none
  is made until the lobby is shown again (`lobby_menu.activated`, order 9) or the match closes
  (`match_recovery.close`, order 9). `SKHID_LOBBY_AHEAD` (off, out, full, half, quarter; the
  bench's) turns it off, keeps the looks out of the scene, or parks them at a scale (half the
  scale is one mip less).
- **Players made ahead.** `srp_near_items` names first weapons too (slot 7); the attachments
  window's list is told as `srp_near_modules(weapon id, module id, slot, ...)` (each module the
  window's double click would put in a slot, `UpgradeWindow.nearSlot`), read into the change
  patch 48 queues for that click: the module's id, the dict id its record on the weapon holds (a
  scope's variant for that weapon, found in the items dictionary as patch 48's record_dict finds
  it: category +228h, name +4h, `srp_scope_fit`), the slot. While the game makes no player (and,
  in the window, after a frame that made none: patch 45 draws the window's weapon at the bench
  only then), the frame asks for the player of the kit shown with the nearest weapon, or the
  window's kit with the nearest module put on (weapon_kit's `Logical`, as patch 48's apply) or an
  item taken off, one at a time: the game's setup_profile with a copy of ours (in the window the
  character's shown copy with the weapon's records written; patch 32's find gives it the kit
  holding the weapon, patch 48's leaves a profile that is not the account's). Made, such a player
  is kept unspawned on a profile of its own (12 at most) and on_player_ready leaves by `dropped`.
  The click (the movie's kit, or setup_profile for the window's kit) shows a kept player that
  draws it at once: the character's next copy becomes the kit asked (the window's: patch 48's
  scratch, its revision too, so the server's answer finds it shown), and the game's own
  on_player_ready is called with a result of ours holding the player (it reads only its first
  resource, +12Ch). A window's kit asked while a player is made is held (a copy of ours;
  setup_profile leaves by `skipped`, so no call waits behind the query) and shown or made once
  that player is in. Every kept player is let go when the window closes, at a match's connect
  and at the unload. Out of the window a player ahead (a weapon near, another kit) is not the
  game's setup_profile but a query of ours of the same request (class 54h, user data vtable
  0xA09F90, type id 0x205BA0, a profile of ours that becomes the player's, our callback): the
  character's one query stays free, so a click's player never waits behind one made ahead. Its 20
  places keep the weapons nearest the pointer (one farther than a new one's makes room).
- `lobby_dress.query` (0x284CB7): the kit a player is made with. `lobby_dress.ready` (0x284F20;
  `dropped` 0x2850D0, its own `ret 4`): a made player is shown, the game's swap, when the target's
  hands are its and not the shown player's (always for an upgrade window's and for a first
  player); else it goes with the query's result and the shown one stays. A player shown is put on
  a profile made for it there, before it is spawned, a copy of the character's copy it was made
  from: base_player::remove(1), on the game's next swap or the lobby menu's unload (0x21D119), runs
  inventory::unload_to_profile (0x2FD2D0) over the player's profile and inventory, reading the
  inventory's item of every armour piece the profile's kit wears with no null check (revision 85
  put a kept player on a newer copy: [0+260h] at 0x2FD6ED, 0x2FD926). No profile is written while
  a living player is on it: a player's own never again; the character's shown copy (which
  start_decal_edit 0x263747 and the upgrade windows read: the kit and the skin's part records,
  +4608h) only while the shown player is not on it. A player's profile is freed after the player's
  last reference went (the patch holds one and looks each frame).
- `lobby_dress.timed_wait` (0xED210, the engine's timed wait on an event): while a cook of the
  lobby's character is in the making (from its start, renewed by each frame of the character
  that sees a player or a skin made, for 3 s) the cooker thread's and the resources thread's waits
  between their turns (their events 0x1B5A688 and 0x1B5A678; 300 ms at most, and a query queued
  for them does not wake them) are 2 ms: a skin's textures no longer wait for the resources
  thread's next turn. `lobby_menu.deactivate` (order 2): the kept skins are let go for a match.
- `lobby_dress.unload` (0x21D155, the lobby menu's unload after it let its player go; it runs from
  game::clear_resources, not for a match): the kept skins and the players of ours are let go; a
  skin being made ends alone.
- `SKHID_LOBBY_TIMING=on` writes, at the start, the timing's sites (`lobby_dress.asked` 0x28A248,
  the click; `lobby_timing.shown` 0x2850CA; the cooks' stages `lobby_timing.player_config`
  0x202500, `skin_configs` 0x204560, `skin_query` 0x127E50, `skin_parts` 0x1284D0,
  `skin_materials` 0x128C00, `skin_done` 0x129067, `skin_given` 0x205810, `translated` 0x109BD0);
  off, the game's bytes stay there. With it on, each skin made, the lobby's hiding, a match's
  first world (`world_load.loaded`, order 10), a match's connect and, for 30 s from it, every
  frame in which the slots change (`game.tick`, order 11) say the lobby's memory: the looks kept, the
  geometry pools, the streamed textures' slots (each pool's at every eighth skin, and what patch
  182 added to the table), the address space and the arenas.

Nothing a match computes. Check: `check_lobby_dress_026g.py` (`lobby-dress`), the crate's tests
(`patches-crate`).

## The lobby's idle goes on over a swap (patch 282)

A weapon change or a kit switch shows another player of the lobby's own character (patch 300: one
made ahead or at the click), and the stock new player starts its idle with a random clip from its
start. The lobby's idle is the held weapon's preview list (player_logic_preview_state::
selected_animations 0x296D00: a random clip, each blended in over 0.3 s), and most weapons share
one list (the AK family's files). `lobby_idle.rs` (`../docs/notes/lobby-dress.md`, "The idle over
a swap"):

- `lobby_idle.replacing` (0x284F2A, on_player_ready before it takes the shown player out): the
  state of the shown player's tree that plays the clip its preview state picked last (the tree
  also plays the held item's own clip, and during a blend the idle before; both nodes' +5Dh are
  FFh): the clip (the length and a hash of its curves), the interval it plays (state +5Ch) and
  the time into it (+64h). An idle with no more than a blend's time (0.3 s) left is not carried.
- `lobby_idle.installed` (0x28504E, the new player in the character's +D2B8h, before its spawn).
- `lobby_idle.pick` (0x296D1E, the pick's index in EAX): until the new player's first frame is
  over, each pick of its is that clip when its weapon's list has it.
- `lobby_idle.start` (0x296E29, animation_lexeme_init's parameters in EDI): the lexeme starts in
  that interval at that time (+3Ch, +40h, read by binary_tree_animation_node 0x394BB0). At every
  preview state's lexeme the clip it picked (its first interval's) is kept by its player: what
  `lobby_idle.replacing` looks for.
- `lobby_dress.frame` (order 5, after patch 300's): the character's updates since the swap, which
  say when the new player's first frame is over.

**Two selections a new player.** The game selects a new player's animations twice before it is
drawn: player::initialize (0x1F2540, on_player_ready's vtable+1Ch call) at 0x1F25EA, and its first
tick, where base_player::tick (0x2DAA60) sets need_to_select_animations (+33Eh, 0x2DAABA) because
inventory::update_weight (0x2FC6E0) summed a new inventory, and tick_animations (0x2D8EE0) selects
again at 0x2D8F42 with the same start time. Each is a random clip from its start, the second
blended in over the first. So both are carried: the two lexemes are the same clip at the same
time, and their blend shows nothing.

**A clip is its curves.** A `.b-spline` is a header (`u16` bones, `u8` events), a record of 48h
bytes a bone and 10h an event, the curves (nine channels a bone, each a `u32` count and that many
keys of a knot and a value) and the events' data. A weapon's own copy of an AK clip
(`weapons/ppsh/.../idle_wpn_loby_6`, the MP-153's, the Remington's) and the AK list's clip named
twice (`idle_wpn_lobby_5`, `idle_wpn_loby_5`) have the same curves bit for bit (630 channels;
22695 and 33578 keys); their files differ in half of each bone record (what the exporter left
there) and in the events (the hands' correctors and IK, each weapon's own times). Two clips of one
name in two folders may be two motions (`tt33/idle_wpn_loby_1` and `ak/idle_wpn_loby_1`), and two
clips of one size and key count too (`ak/idle_wpn_loby` and `ak/idle_wpn_loby_3`). So a clip is
told by its curves' length and hash, never by its name or its whole bytes.

A weapon whose list has not that clip (the TT-33's and the PKP's lists against the AK family's)
gets a cross-fade from the old idle:

- `lobby_idle.replacing` holds the old idle's clip (a reference of ours, lock xadd +DCh, given
  back with the game's release 0x11450, `engine_managed_release`).
- `lobby_idle.pick` lends that clip the list's place the game's pick chose (the place's managed
  pointer, the list's own put back at `lobby_idle.start` in the same call: 0x296D1E..0x296E29 has
  no way out and reads the place only to take the clip, 0x296D33..0x296D51): the new player's
  first lexeme is the old clip at the old time.
- Its next selection (its first tick's, above) picks the weapon's own clip, which comes in with
  the preview state's 0.3 s blend. `lobby_dress.frame` (order 5, after patch 300's, which has
  order 1) sets the player's +33Eh at each update until that pick, so a selection comes whatever
  the inventory says.

**The hands.** A clip's hand events (`left_hand_ik`, `right_hand_ik`, the two correctors) set the
held weapon's hand IK and finger targets at their knots (the lobby idles' at frames 0 to 12), and a
lexeme started inside its clip passes none of the knots before its start; the targets are the
weapon's state (the object at weapon+1820h, vtable 0xA04C34: solver +200h, two hands of 33Ch,
target +330h; corrector +8D0h, two hands of 130Ch, target +1304h; a world restores them apart
from the tree, 0x2988A0). So `lobby_idle.start`, when it starts a carried clip, gives the new
weapon's hands the targets the old player's weapon had at `lobby_idle.replacing` (the one before
each the same, no change running), as a restore writes them; else they stayed the constructor's
(IK 4, the gun's hand bone; fingers 0, the idle set) until the clip's next knot or its end. A
lent clip (the cross-fade) gives none: the old clip's targets are the old weapon's (the AK
family's lobby locators), which another family's clips may never set again (the PKP's have no IK
event; the TT-33's put the left hand at its own place at frame 4 or 5).

`SKHID_LOBBY_TIMING=on` says each case in the patches' log, with the clips' names, and every pick
of the shown player's that nothing carries with how far the idle before was. Nothing a match
computes.

## The particles' turbulence in Rust (patch 297, unreleased)

particle_emitter_instance::tick 0x35EEB0 calls every visible action's update (vtable slot 4) for each
live particle, every frame, on the render thread. A turbulence's (0x36B5D0) is the most expensive: in
the rev82 Fire Station replay (`private/perf-render-1204`) about 29 % of particle_world::tick's
samples were in it and its callees: three fractal noise sums of the particle's lifetime (0x3679A0
"Perlin", 0x367A40 "Smooth Perlin"), each octave a noise1 call (0x3678F0) through an x87 floor call
(vostok::math::floor 0x1E800, arguments passed by fld/fstp), then three x87 fsin, a normalize
(0x38830, an x87 1 / sqrt) and fabs, sqrt and get_linear_lifetime calls.

Patch 297 gives each turbulence action a copy of its vtable whose update is Rust
(`particle_turbulence.rs`): the two places that make one (construct_action 0x364F10 at 0x365776,
create_action_by_index 0x372430 at 0x3728D8) put the copy in its vtable word. The update works the
same steps in the same order: SSE floats where the game's are SSE, the floor's bit trick as integers,
the sine times its ratio as vostok::trig's `sin_times` (the double within 2^-49 of the true product,
the x87's float when it is not within 2^-35 of a float midpoint, refused otherwise), the normalize's
x87 inverse root and its y and z products as SSE floats. The render thread's x87 control word is
007Fh (precision 24) and its MXCSR has FTZ and DAZ (measured in the replay with the patch's check):
at precision 24 fsqrt, fdiv and fmul round to a float as sqrtss, divss and mulss do while every
value is a normal float, and the patch's SSE runs under the game's MXCSR.
It hands the particle to the game's own update for a box or sphere domain with a size (the particle
can be outside it: the game's test and transform), a refused sine (about 0.3 % of the axes), x87 or
SSE modes other than the render thread's (precision 24, round to nearest, masked), a subnormal in
the normalize, a noise kind
whose gradients the game has not made yet (its first call makes them), over 65535 octaves, and a NaN
position (its payload would depend on the operands' order).

Exactness: `particle_turbulence`'s tests check the floor on every float and the normalize on 2
million vectors against the game's instructions on the CPU at precision 24; vostok::trig's check `sin_times`
against `fld / fsin / fmul / fstp` at precision 24, 53 and 64 on 400 million products. The check
`check_particle_turbulence_026g.py` runs the original's update and the copy's on 60000 made-up
actions and particles and compares every byte they leave. SKHID_TURBULENCE_CHECK=1 in the game runs
both on every particle and logs how many matched and the cycles each took.

Rendering only: nothing a match computes reads a particle.

## The particle emitter's box in SSE lanes (patch 298, unreleased)

particle_emitter_instance::tick 0x35EEB0 grows the instance's box (+14Ch min, +158h max) by every
live particle each frame, on the render thread (0x36015A..0x3606C5): its render position P (+14h), P
+ s and P - s with s half its size's x (+74h times 0.5), and P + s and P - s once more. Each point,
axis by axis, is a compare and a branch for the min and one for the max, each result stored to the
stack and the three read back as a qword and a dword to be written to the box: 30 branches and ten
qword reads of two separate dword stores, which the CPU cannot forward from its store buffer.

Patch 298's code hook (`particle_bounds_026g.asm`) jumps from the block's first instruction to the
same growth in SSE lanes: minps min, point (min < point ? min : point: the point when they are
equal or either is NaN, as the game's `comiss point, min / jbe` takes it) and maxps max, point (the
same for `comiss max, point / jbe`), P + s and P - s as addps / subps, the five points in the game's
order, then back to the tick at 0x3606C5. The stack's temporaries are read by nothing after the
block, and every register it leaves changed is written before it is read after it; XMM5 (the time
delta) is kept.

Exactness: `check_particle_bounds_026g.py` runs the block in both exes on 200000 made-up particles
and boxes (NaN, infinities, subnormals, -0 and +0, equal coordinates, the MXCSR's FTZ and DAZ) and
compares the box bit for bit, XMM5 and the kept registers. One exception it cannot see (Unicorn
does not model DAZ in MINPS/MAXPS): under DAZ (the engine's MXCSR 9FC0h) a real processor takes a
subnormal input of MINPS/MAXPS as zero and returns a selected subnormal as +0 or -0, where the game's
MOVSS keeps the subnormal's bits (on a Ryzen 9 5900X, `maxps(-1.0, 0x00000400)` gives 0 under 9FC0h
and 0x00000400 under 1F80h). So a box coordinate can differ by under 1.2e-38 from the game's when a
particle's coordinate is subnormal: nothing visible. On this machine (Ryzen 9 5900X, both
sequences on 2000 particles with the instance's box, `private/perf-particles-cpu` bench) the game's
block takes 224 cycles a particle, the patch's 23.

Rendering only: nothing a match computes reads the box (the renderer's culling of the emitter).

## A bone's layers from the animations that reach it (patch 296, unreleased)

computed_local_bone_matrix (0x3B23A0) makes each bone of every pose (the drawn bodies in mt_draw,
the hit models, the held weapons, the head after each world restore): a transform per layer
(computed_local_bone_transform 0x3B2050), joined into the matrix. Each layer's call walked all the
pose's animations for the few of its object, weighted, of that layer and of the bone's mask, made
three lists on the stack and ran the three mixes even when nothing reached the layer: L walks of N
a bone. The patch (`animation_layers_026g.asm`, a `code` hook of the Rust patch animation_layers)
walks them once a bone, keeps those of the object, weighted and of the mask in their order, and
makes each layer from its own as the game does (the same evaluate_frame calls, the weights copied
through the x87, layer 0's normalization instruction for instruction, the same mixes); a layer none
reaches is what the mixes give an empty list. Then the game's join from 0x3B2400.

The same floats and the same overweight flag: no `simulation_changes.tsv` row. Checked with
`check_animation_layers_026g.py` (Unicorn; `tools/check animation-layers`) and in a replay
(`../docs/notes/client_patch.md` section 3.130). Not played.

## A quaternion's six sines and cosines in one pass (patch 299, unreleased)

quaternion::quaternion(float3 angles) (0xED2E0) turns the Euler angles of every animation of every
bone into a quaternion: a sine and a cosine of each half angle. Patch 136 gave each of the six the
float the x87's would round to through a Rust `call` hook, one reduction and one kernel each. The
patch (`quaternion_angles_026g.asm`, a `code` hook of the Rust patch quaternion_angles) keeps the
game's halving and its combination and makes the six in one pass: the x and y halves two lanes of SSE2
doubles, then z, one reduction a half for both fdlibm kernels, patch 136's constants, operations,
order and refusals; a refused one is the game's own function. Patch 136's six hooks are gone; its
axis-angle sine, cosine and atan2 and its knot search stay.

The same floats: no `simulation_changes.tsv` row. Checked natively on every float against the x87
(`test_quaternion_angles_026g.c`, `tools/check quaternion-angles` on a sample) and with
`check_animation_math_026g.py` (`../docs/notes/client_patch.md` section 3.131). Not played.

## Measure performance (patch 286, unreleased)

The launcher's settings gear (launcher patch 18) writes `srp_perf_collect on|off`; with it on, every
match's seconds of patch 285 go to `game\logs\srp_perf.<start>.log` and the match's summary to the
server (client report kind 6, `srp_validate::perf_report`, logged in `logs/perf.log`)
(`../docs/notes/perf-readout.md`, "Collected").

- `static_info.options_read` (order 10, after patch 154's map id): with the setting on, the match is
  recorded: the render options' resolution, preset and six graphics settings read (`[0x2260498]`,
  `vostok::render_stage::graphics_options`; the note's "Where the settings come from"), its file made (`run_log::Kind::PERF`:
  its folder, the oldest past 100 files or 500 MiB deleted, the stamp's next name).
- `player_icons.update_start` (order 10, after patch 285's): every second patch 285 put on its board since
  the last written (by its run and number), the header first (the renderer known then), a row, the
  summary's counts.
- `match_recovery.close` (order 8, after the other reports): the summary told through the match's link
  (`Connection::tell`, once) and logged; the file closed.

Nothing a match computes. The server must ship with it (kind 6). Not played.

## A weapon's wall penetration (patch 317, unreleased)

The weapons' armour penetration rolls 2112-2114 become wall penetration, +8/+9/+10 % (the owner,
2026-12-09). Each weapon config has `parameters/srp_wall_pierce` at 0, which the rolls raise
(`wall-pierce-rolls-1.json`). The patch reads a weapon's cooked value w when the weapon is made
(`sights.made`, after patch 206) and keeps it until the weapon is destroyed. In try_pierce
(`bullet.wall_armour`, 0x32D989), before patch 175's k, a bullet of that weapon (its +0Ch is the
weapon + 10h) weighs the wall's armour as A / (1 + w): it gets through when P > A / (1 + w) and keeps
k of that A. The bullet's own piercing, a body's hit and the world are unchanged. A simulation change
(the `next` row). `check_wall_pierce_026g.py` (`tools/check wall-pierce`) runs both sites in the build
and the original (client_patch.md 3.137). Not played.

## Room for a match's inputs (patch 318, unreleased)

A match's world keeps three kinds of lists of 27 nodes, the oldest dropped for a new one:

- each place's inputs (`game_world_core` +2FCCh the player inputs, +89D8h the profile inputs; 480h a
  place);
- the times of a place's inputs that came from the network (+0E3E4h, +10330h; 190h a place: the
  duplicate test of `change_input`);
- the input events, the core's first member: one event (1C0h bytes) for each time some place's input
  changes, every place's in one list. `insert_impl` 0x2D1100 finds the event of a time or makes one
  and marks the place in it; `tick_events` 0x2D21E0 steps the world from one event to the next.

Each list has a pool of its own over 27 nodes inside it, and a full pool evicts the list's oldest
node for a new one (the allocates 0x1FCB60, 0x1FCB00 and 0x2D3D70; the evictions 0x2D48B0 and
0x2D4BE0). The game replays its inputs: up to its history's 550 ms when a relay comes for a tick it
has played, and from a loaded world's time to the present, 0.6 to 1.2 s and more, when it is resynced
or enters. With more than 27 in what is replayed the first ones are gone, and that game is out of
step. The events fill first: a tick in which anyone's input changes is one, 27 in 1.35 s (so a world
loaded later than that after its snapshot was played wrong whatever the players did), and each change
of a fire key inside a tick (0xDD) is one more. Live, 2026-12-08: a key down and up every 20 ms put
71 to 102 events within 550 ms, and the other games of its four matches were resynced 4 to 51 times a
minute (1 to 3 in the same players' matches without it, whose busiest 550 ms had 33 to 48 events).

The patch (`input_list_room`, six lohooks) gives a place's lists 128 nodes (0.46c2 keeps 125) and
the input events 512 (a world on its way is replayed over 4 s at most: 80 ticks, and the rest for
the changes inside a tick):

- `input_list.nodes_built` (0x2D5338, ESI the list), `input_list.times_built` (0x2D47A6, ESI the
  list + 4) and `input_list.events_built` (0x2D3BF2, ESI the list): after a list's constructor built
  its pool over the 27 nodes inside it (0x5A240 at 0x2D5333; 0x2D5400 at 0x2D47A1; 0x2D3E40 at
  0x2D3BED), the pool is seated over a room from the process heap, zeroed: its buffer, its capacity,
  its free chain. These are every construction's sites (a place's lists: their vectors' resizes
  0x2D4050 and 0x2D41D0, from the world core's set-up at 0x2D3930 and from `deserialize` 0x2D0B70
  for a replay's seek; the events: the world core's constructor, 0x2CFEA1).
- `input_list.nodes_destroyed` (0x2D473E) and `input_list.times_destroyed` (0x2D483E), ESI the
  list: in the destructors' loops 0x2D4700 and 0x2D4800, after the game's clear (0x2D53C0) put every
  node back, the room is freed and the pool put back over its own 27 nodes, as its constructor left
  it. The loops are every destruction's (the resizes, `deserialize`, the world core's destructor
  through 0x2D0220 and 0x2D0260).
- `input_list.core_destroyed` (0x2D5766, ESI the match): in `pvp_match_core`'s destructor, after
  its world core's (0x2D02A0 at 0x2D5761, that destructor's one caller), whose last act clears the
  events (0x2D3DF0 at 0x2D04D9): the events' room is freed and their pool put back over its own 27.

Why a room can take the nodes' place: the lists' code reaches a node only through the pool's free
chain and the list's links. Read for it: the allocates, the evictions and the clears above, and
every function that reaches the lists: a place's (the ones that take its vectors' addresses:
`change_input` 0x1FAB50 and 0x1FB730, `move_input` 0x27D2D0 and 0x27DCD0, `discard_input` 0x27D820
and 0x27E200, the senders 0x27E9F0, the reset 0x2D0550, `deserialize`, the set-up, 0x2D4AB0, the
snaps 0x2D4E40 and 0x2D4F80) and the events' (the ones that read an event's links or time:
`insert_impl`, `erase_impl` 0x2D1340, `process_events` 0x2D2180, `tick_events`,
`on_player_entered_match` 0x2D1EF0, 0x2D37B3, the reset, `deserialize`, the snaps, the discards and
the senders). None reads a pool's buffer or its capacity as a number of its own, none copies a list
into a room of its own, and a node goes back by a push on the chain (no range check); the nodes'
stride and the buffers' sizes are in the pools' constructors alone. A world does not carry the lists
(0xE8 loads with mode 1), so nothing a game sends or hashes changes.

When the heap gives no room a list keeps the game's 27, with a line in `srp_patches.log`. A match of
20 places takes 81 rooms, 490 KB in all (the events 224 KB). `check_input_list_room_026g.py`
(`tools/check input-list-room`) runs the game's own constructors, allocates, clears and destructors
in the original and the build: 27 nodes and the 28th the first again in the original; 128 (512
events) and the next the first again in the build; the rooms of destroyed lists freed once each and
their pools over their own nodes again; new rooms for lists built again; a heap that gives nothing.
At four stack alignments (1636 cases). Not played.
## A round's own bonuses (patch 342, unreleased)

The 12.7x54 PT becomes a support round (the owner, 2026-12-09; `docs/notes/round-bonuses.md`). A
round config's `data/srp_wall_pierce` r and `data/srp_chamber_time_k` k (ammo.tsv's `wall_pierce`
and `chamber_k`; the PT's 0.4 and 0.75) are read when its data is loaded (`rounds.loaded`,
ammo_data::load's entry 0x332440) and kept by the data's address until its item is destroyed
(`rounds.item_gone`, 0x2FFC28). Patch 317's try_pierce weighs a wall as A / ((1 + w) + r) for a
bullet of that round (its +40h); the chamber state's clip plays at its speed / k while the round is
its weapon's ammunition (+538h; `rounds.chamber`, 0x30E592), so the bolt takes k of its time. A simulation change (the
`next` row). `check_wall_pierce_026g.py` and `check_round_chamber_026g.py` (`tools/check
wall-pierce`, `round-chamber`) run the sites in the build and the original (client_patch.md 3.139).
Not played.

## The view depth in 32 bits (patch 343, unreleased)

The owner, map 500's corridor (spot 4), 2026-12-09: "shadow changing as you move the camera". Every
stage after the G-buffer rebuilds its points from `$user$position`, the linear view depth, which
create_targets (0x162DA0) made R16_FLOAT: steps of 2 mm from 2 m, 4 mm from 4 m, 8 mm from 8 m.
Patch 240's contact occlusion (`../shaders/sm_4_0/ssao_contact.ps`) takes its normal and its
samples' angles from neighbouring texels of it, and on a wall seen at a slant the steps read as
corners: occlusion in bands along the lines of equal view depth, bent by the texel grid into arcs,
which cross the wall as the camera turns. `POSITION_PRECISION` makes the target R32_FLOAT (DXGI 41;
new_rt's format push at 0x163561) and gives 41 four bytes in bytes_per_pixel's table (0x162910;
the table's 5 jumped through the jump table's missing sixth entry, since nothing made a format-41
target before).

Cost: 2 bytes a pixel of video memory (7 MiB at 2560x1440; the game's own count of its targets 364
-> 371 MiB); LIKELY no address space of the process (a render target; not measured on Windows).

Shown by headless captures (`../scripts/capture/capture.py`, map 500, the owner's settings,
2560x1440, AO quality 2, no player): the right wall's points seen from two looks 6 degrees apart,
blurred over 9 pixels, changed by a mean of 0.475 of 255 (99th percentile 2.94) with the live exe,
0.110 (0.41) with this one, 0.106 (0.38) with the occlusion off; over the whole frame 0.40 -> 0.18,
pixels changed by more than 2: 2.9 % -> 0.3 %. In a turn of 0.5 degrees a frame the same: 0.35 ->
0.16. The occlusion's arcs are gone from the wall and the floor (`private/renders/image-stability/
shade/`). Not played; not run on Windows. See `../docs/notes/renderer-026g.md` 1.1.

## The players' icons: a frame's moves set on the markers (patch 321, unreleased)

update_player_icons sends the icons movie every changed row of its table each frame, an Array of
Objects to `root.set_player_icons_props`, which loops in ActionScript; an icon on the screen moves
every frame, so that is an ActionScript call a frame. The patch (`icons_on_change`, site
`player_icons.flush` 0x23ACBE, before the flush) sets a row whose only changes are its place and
its alpha on its marker itself (`HUDIconLayer.markersById[id]`: `x`, `y`, `scaleY`, `scaleX` = z x
baseScale, `alpha` = a / 255, the members and order of the movie's own code) and zeroes its dirty
byte; the rest go the game's way, and the movie is invoked only on a frame with one. A movie without
`markersById` gets every row the game's way. **Ships with the player icons movie of the same tree.**
Nothing a match computes. `tools/check hud-icons-on-change` (Ruffle) compares the two ways marker by
marker; docs/notes/hud-icons-on-change.md has the measurements. Not played.

## Reduce input lag with either renderer (patch 349, unreleased)

The owner, 2026-12-10: "0.69 had option to reduce input delay in the engine, we only have this for
dxvk". Retail 0.69d0's "Minimize input lag" (`minimaze_input_lag`) lets the logic thread run no frame
ahead of the render device's last ended frame instead of one; nothing else reads it
(`../docs/notes/low-latency.md`). This patch does the same in 0.26g's engine_world::logic
(`low_latency`, `vostok::logic_pace`), switched by the existing `srp_dxvk_low_latency` (the Vulkan
options' "Reduce input lag", which DXVK is still given at the start), read at every logic frame, with
either renderer:

- `engine.logic_lead` (0x1A404) and `engine.logic_lead_again` (0x1A593): the test of the logic's lead
  (`inc` / `cmp [ebp+2ECh]`) allows no frame: the render's frames ended one lower before the game's
  `inc`.
- `engine.logic_wait_poll` (0x1A4FF, the wait's try of an apc call): with none queued, a wait of at most
  1 ms on an
  auto-reset event (CreateEventA, new library row 0x8700EC), made at the first such wait;
  `render.frame_ended` (0x1F1B6, end_frame_logic after its count went up, the render thread) sets it
  once it exists. Windows refusing it: one log line, the Sleep.
- Off: the game's tests and Sleep. Log: `low latency: on/off`; `SKHID_LOW_LATENCY_STATS=1` a line every
  1000 logic frames of the logic's lead after its tick.
- Nothing a match computes (no simulation_changes row). `tools/check low-latency` (Unicorn) and
  `cargo test -p patches low_latency`. Not run on Windows; not played.

## An own input after a long frame (patch 351, unreleased)

A game makes its player's input at its frame's time. Unless the input is a precise one (a change of
the fire key off the grid, sent with its ms in the frame that makes it), it is sent from the next
50 ms tick: the first frame at or after that tick moves the input onto it (`snap_input` 0x2D4E40 a
player input, 0x2D4F80 a kit choice: `erase_impl` at the input's time, `insert_impl` at the tick, the
node's time), replays its world from the state before the input and sends it. The sender
(`synchronize` 0x27E6D0) takes only the input events newer than the newest simulated time less the
event horizon, 500 ms (0x27E70C..0x27E75E).

- **The fault** (the original's). When the frame after an input comes 500 ms or more after the
  input's tick, the input is moved into the game's own world at that tick and skipped by the sender
  in the same frame; nothing sends it later. The game plays a key or a turn no other game has, its
  hashes differ from that tick on, and the server resyncs it. Seen in a local match of three games
  (an input at 57.731, the next frame at 58.492: the game's log has the replay from 57.700, its
  datagrams carry no input). A frame less late sends the input late by the gap: every other game
  replays that far back, or the server refuses it and the game must take it back, which it can only
  while its history still holds the tick.
- **The patch.** At the moment an own input is put on a tick nobody has been sent it, so the tick is
  still the game's to choose. Once the frame is 150 ms or more past the input's own tick (`REACH_MS`:
  the longest way an input may take to the server and still land at its tick in the
  bound on late inputs draft #3547 proposes), the input goes on the last tick before the frame
  instead. The two sites are where `snap_input` makes the tick; the handler changes only that
  number, and the game's own code after it moves the input, marks the world valid up to the state
  before the input's old time (every state before the gap is still held: the snap runs before the
  frame moves the world) and sends it in that frame.
- **What the player gets.** A key pressed or let go, or a turn, just before a hitch of 150 ms or
  more acts after the hitch, not during it: at most the hitch later. His own screen and the others'
  agree; nobody replays the hitch's length for it. Under 150 ms nothing changes.
- **What it leaves alone.** An input on its tick, a precise one, one that holds a part from the
  network, one with a newer input of the list at or before the tick it would go to (the frame's own
  new input is at the frame's time, after it), a world at its grid's origin: the game's own tick.
  A replay has no local place and never runs the snaps (0x2D2E16). Nothing a match computes changes
  (no `simulation_changes.tsv` row): only which tick an input the game has not sent yet carries.
- **Not this patch.** An input sent in time and refused by the server after the game's history has
  lost its tick (a line that drops datagrams for a few hundred ms) still ends in a resync: the
  oldest state the game holds already has what the input did.
- `tools/check own-input` (`check_own_input_026g.py`, Unicorn: the game's change_input, snap_inputs,
  synchronize and discard_input over frames of 16 to 1500 ms) and `cargo test -p patches own_input`.
## A second of kept worlds (patch 353, unreleased)

A game keeps a state of its world for each 50 ms tick and plays again from one of them when
something changes a tick it has played. It kept 11 (500 ms): `pvp_match_core_cook::on_resources_loaded`
counts 128 with `-debug_hash_mismatch`, 1 on a server and (`max_ping_time_in_ms` + 250) / 50 + 1 on a
game (0x2CBFDC..0x2CC011), and the count becomes the bytes of the states' pool (0x2CC012; a state is
0C0BCCh; the pool takes its capacity from the bytes, 0x2D3EA0).

The server's answer on a game's own input (0xF1/0xF2 "drop it", 0xEF/0xF0 "it went to another
tick") is taken only while the game has a state from before the input's tick (`discard_input`
0x27D820 and `move_input` 0x27D2D0 search the states for one, 0x27E6B0; none is "cannot find game
state"). Past that the input stays in this game's world and in no other, and the game is resynced.
Live, 2026-12-07 to 12-11: where a line lost its datagrams for 200 to 450 ms, a game's inputs
reached the server 370 to 520 ms late, were refused, and the answer landed 450 to 600 ms after
their tick: 79 of 250 resyncs (`../docs/notes/resync_line_loss.md`).

The patch (`history_depth`, one lohook at `match_core.history_sized`, 0x2CC012, where the three
counts meet): a game's count is 21 at least, so a state from before a tick is there until 950 ms
after it. A server's 1, the debug option's 128 and a count above 21 are the game's own.

- **The event horizon is not changed** (`game_world_core` +18FB4h, 500 ms): which tick is hashed
  and uploaded, from when the game sends its inputs, and the age past which a relayed input is
  moved to a tick of the game's own are as before. How late an input may land at its tick is the
  server's rule and is not changed either. The states only let the game take a correction that
  arrives late.
- **Memory.** The states are in the cook's own room, 112 MiB of the executable's zero-filled data
  (0x2261E38; its size at 0x2CBBB7), sized exactly at the match's creation and tested there
  (0x2CC029, "not enough memory for creating new match"): no address space is taken. Ten states
  more are 7.9 MB of that room touched at most, and ten times the six section blocks of patch 98
  (0C000h together) from the multithreaded arena.
- **What reads the states** was read for it: `move` goes back to the newest state at or before the
  earliest changed tick, or the oldest it has (0x2D2ECD..0x2D2FE3, 0x2D3C20); the horizon's state
  is found by time (0x2D0B30, 0x2D1070); the pool evicts the oldest (0x2D3F90, 0x2D4C30); the late
  join's shift walks the list. A tick played again is captured into the state it had
  (0x2D22F5..0x2D230A) and a state's hash is made once (+0C0BB8h): the states between a late
  correction's tick and the horizon keep the hashes they were reported with, and the next report
  is of a state not hashed before.
- A game that takes a late answer has reported a few ticks wrong by then; the server takes a
  disagreement that ends for what it is and does not resync it.

`check_history_depth_026g.py` (`tools/check history-depth`) runs the cook's count in the original
and the build at every `max_ping_time_in_ms` a game may have, with the debug option and on a
server, to the room's test; the pool over the counted bytes; and the search an answer makes over a
full history (a state found up to 450 ms back in the original, 950 in the build). Not played.

## A late relay at its tick (patch 354, unreleased)

The server relays each input at one tick to every game. A game that gets a relay more than its
event horizon (500 ms) after the tick does not play it there: `change_input` moves it to a tick of
this game's own (0x1FAD4D, "input is moved"; `match.md` section 5.1), its world differs from the
others' from then on, and it is resynced. While a game kept the horizon's 11 states it could do no
better. Live, 2026-12-07 to 12-11: 72 of 250 resyncs were relays that a downlink's silence of 400 to
900 ms, or a stretch of heavy loss, kept from a game for longer
(`../docs/notes/resync_line_loss.md`).

The patch (`late_relay`, two lohooks): at the test of an input's age in `change_input<player_input>`
(`change_input.player_age`, 0x1FAD37: `mov eax,[ebx+18FB4h]`, then the input's time added and
compared with the world's present) and its twin in `change_input<profile_input>`
(`change_input.profile_age`, 0x1FB916), an input **from the network** that is older than the horizon
stays at its tick when the world keeps a state from before it (the search `discard_input` makes,
0x27E6B0, here `vostok::input_age::InputAge::has_state_before`): EAX is the input's age and one, and
the game's own compare keeps it. With patch 353's 21 states that is up to 950 ms after the tick.

- **Not changed:** an input inside the horizon; this game's own input (not from the network: after
  a long frame it is still moved, the server has not seen it at that tick); an input older than the
  oldest kept state (moved, as before); a server; the input too far ahead; `-reject_inputs`.
- **It is not a longer reach for late inputs.** Which input is relayed at its tick, and until when,
  is the server's rule (the other games' event horizon and, with the bound of
  `clocks_and_late_inputs.md`, the sender's own line). This game only plays what the server relays
  where every other game already has it.
- The world then plays again from the state before the tick (`move`, 0x2D2ECD), up to 20 ticks.
  The states between the relay's tick and the horizon were hashed and reported before it came;
  the game is wrong in the server's eyes for those reports and right from the next, which the
  server takes for what it is ("disagreed ... and agrees again; not resynced").
- **The server** sends a relay until its last copy can reach the game inside its history
  (`RELAY_TAKEN_MS`, 950 ms after the tick less the way; 450 before) and counts one as missed
  only past that. **It needs every game of the match to have this patch**: a game without it
  moves a relay that comes after its horizon, which the new server counts as delivered in time.
  The executable's part is safe under an older server.

`check_late_relay_026g.py` (`tools/check late-relay`) runs both tests' blocks of the game's code in
the original and the build over histories of 21, 11, one and no state, for every age, from the
network and local, on a game and on a server. Not played.

## No Scaleform AMP server (patch 376, unreleased)

The exe's Scaleform is built with AMP, its remote profiler. GFx's `System::Init` (0x5057F0) ends in
a jump to `AMP::Server::Init` (0x542600), which makes the server (a heap named "AMP", a 0x270-byte
object, vtable 0x8C05E0) and stores it in the singleton 0xAF3128. Nothing of the game uses a
profiler, and the server works all the same:

- `flash_renderer::present` (0x2AF0F0) calls its `AdvanceFrame` (0x543A90) every frame on the render
  thread: with no profiler attached it still walks its lists under their locks, and in the first
  walk (0x53F350) empties its list of movie statistics and makes it again, a 12-byte handle
  allocated for each movie alive.
  0.36 to 0.55 % of the render thread in four replay profiles of revision 87 (0.03 ms a frame; 8 to
  11 % of everything under `present`; #3698), whatever the HUD shows.
- Every new movie asks it `IsEnabled` (0x520635, slot +38h), takes its 288-byte statistics object
  from the AMP heap and registers (`AddMovie` 0x53E510); load processes and loaders register too.

`AMP_SERVER_NOT_MADE` (two sites, five bytes changed):

- 0x505802: the jump goes to `AmpServer::GetInstance` (0x50E9C0) instead. With the singleton empty
  it makes the library's own null server (the static 0xAF312C, vtable 0x8BDD30, every slot a stub)
  and returns it from then on. It is made here, before any other thread can ask for it
  (GetInstance's first call is not safe from two threads at once).
- 0x86EF50: GetInstance registers this exit handler for the static, and it sets the static's vtable
  to the abstract base's (0x8BDC40, every slot `_purecall`) while the game closes. It returns at
  once, so the null server stays whole to the end, as the server did (nothing destroyed it: the
  singleton's only references are GetInstance's and Server::Init's).

Read in the code, slot by slot (60 slots, +00h to +ECh): each of the null server's stubs pops what
the server's function pops, and the 122 calls of GetInstance use these answers:

| what the game asks | the server, no profiler attached | the null server |
|---|---|---|
| `AdvanceFrame` (+04h, `present`) | the work above | `ret` |
| `IsEnabled` (+38h: a new movie 0x520635, a load process 0x56A8E9, three ActionScript 2 calls) | yes, so they register | no: the movie's statistics come from its own heap (0x5206A1) and go with it; a load process has none (every reader of its +358h takes a null) |
| the profiling questions (+3Ch to +48h; +40h in every timed scope, 0x2B8850) | no | no |
| +4Ch (how the statistics are collected: 0x56DBF0, 0x56FEF0, 0x5705B0, reached from the server, from a scope that is profiling, or from `Movie::GetStats` 0x512260) | yes | no: the other walk, over statistics nothing has filled |
| `GetProfileLevel` (+50h, 22 calls) | 0 | -1: each is compared with 1, or comes after a no to +40h |
| registering and unregistering (+90h, +94h, +9Ch to +CCh, +D4h, +E0h), a log line's copy (+84h to +8Ch) | lists and messages made under locks | nothing |
| `FindMovieByHeap` (+98h, the ActionScript 3 heap limit 0x7991C4) | the movie, for the collection's timing scope | none: the same collection without the scope (0x799254) |
| `GetNextSwdHandle` (+D0h) | a counter, read back only by AMP calls (+D4h) | 0 |
| `GetDisplayStats` (+E4h, the renderer's timed scopes) | an object the scope drops (not profiling) | null, which the scope takes |

So nothing drawn or computed changes; no "AMP" heap (22 KiB in the memory profile), no per-frame
step, no registering, and a timed scope's question is answered by a stub.

`check_amp_server_026g.py` (`tools/check amp-server`) runs the end of `System::Init`, the exit
handler, `present`'s call and a new movie's question in the original and the build. Not run in a
game: that movies load and unload and that the game closes cleanly are read from the code above.
