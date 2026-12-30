# Skhid 0.26g — what changed

Changes for players of the Skhid server (026g.skhid.link), newest first.
All times are UTC. A time is when the change reached the players' server or
their download, taken from the server's own records.

Where a rule was changed more than once, it is written down once, at the
release that made it what it is now.

---

## 30 Dec, 16:43 — Whisper of Freedom, Monolith “Veil” and faster animation (update required)

<!-- Revision 118 (026g-rev118), released 2026-12-30 16:43 UTC. -->

Start the game through the launcher to download **about 252 MB** from revision 117.
**Replays recorded before revision 118 no longer play.**

### New equipment

- **Whisper of Freedom** is a level 3 scouting outfit of six pieces. Wear all six to move backwards **12% faster** and to be heard from **15% less far** when you walk.
- Right-click the hood and choose **Cover face** or **Uncover face**. Both positions have the same protection, bonuses and set credit.
- The cape takes the backpack slot. It carries nothing, and makes you faster instead.

| Whisper piece | Armour | Weight | Bonus | Silver |
|---|---|---|---|---|
| Hood | 62 | 2.4 kg | Aim time −8% | 75,000 |
| Jacket | 84 front, 77 back, 72 arms | 8.5 kg | +2 pockets, 2 ammo bags | 95,000 |
| Cape | – | 1.2 kg | Stamina spending −10%, movement +3%, movement while aiming +6% | 30,000 |
| Trousers | 78 | 2.8 kg | Pocket size +1, crouch speed +12% | 47,500 |
| Gloves | 74 | 0.6 kg | Chambering speed +8% | 23,750 |
| Boots | 78 | 1.5 kg | Movement while aiming +6% | 23,750 |

- **Monolith “Veil” helmet**, level 3, at the independent traders for 75,000 silver: 72 armour, 80 isolation, 4.5 kg. It fits the Monolith “Reliquary” exoskeleton.
- Wear the Veil helmet with the Reliquary exoskeleton and hits to the head and face cause **15% less pain**. Direct damage stays the same.
- The original Reliquary helmet keeps its medkit bonus. The suit gives the bonus of the helmet you wear, never both.

### Performance

- Character animation, collision and physics run on new, faster code. Working out a character's pose takes about a fifth of the processor work it did, so matches with many players should feel smoother.

### Lobby

- The general chat tells you when the next game night starts and how many players signed up. Sign up in Discord.
- The equipment screen shows the set bonus for either Monolith helmet on the Reliquary suit.

## 29 Dec, 12:06 — Smoke grenades, equipment set bonuses and upgrade shortcuts (update required)

<!-- Revision 117 (026g-rev117), released 2026-12-29 12:06 UTC. -->

Start the game through the launcher to download **about 147 MB** from revision 116.
**Replays recorded before revision 117 no longer play.**

### Equipment and upgrades

- All 47 equipment sets now give a bonus when you wear all their pieces. Seven level 3 sets gained bonuses.
- The [equipment wiki](https://skhid.link/wiki/equipment?lang=en#armour-sets) lists sets by level and shows icons for each set and its pieces. Open an item to see which set it belongs to and what the full set gives you.
- The wiki now links the **Overdose protection** bonus on Monolith “Reliquary” to the [overdose calculator](https://skhid.link/wiki/formulas?lang=en#formula-overdose).
- In **Upgrade**, double-click an item to fill the first slot. Once that slot is filled, double-click a spare to add it as the **Donor**. You can also right-click a spare and choose **Donor**. Comparison windows no longer get in the way when you drag an item.
- With both items in place, press **Enter** to upgrade. Press it again after the upgrade finishes to **Continue**.

| Level 3 set | New full-set bonus |
|---|---|
| Combat | Grenade throw time −6% |
| Keeper | Artifact recharge time −5% |
| Molot UM-2 | Reload speed +10% |
| Omicron | Stamina regeneration +6% |
| OZK-18KB | Anomaly damage taken −5% |
| Sniper | Chambering speed +8% |
| Veles | Weapon switch speed +15% |

### Smoke, lighting and performance

- Smoke grenades now spread over small dips in the ground and still stop at walls. Regular and toxic smoke keep their grey and green colours in shadow and give better cover up close, even with anomaly smoke behind them.
- Reduced flicker in highlights and reflections with **Lighting quality** set to **High**.
- Optimised animation, model updates and particle effects.

### Private matches

- Use `~demo_record` to fly the camera and `~demo_play` to replay your last camera movements in the same match. `~demorecord` still works. Fixed lights disappearing when you enter free flight.
- Added `~collision spawn|research|batteries` to show player spawn points, Research capture areas or battery drop locations.

### Interface

- Restored the blue **Military Medkit** icon in the quick-use bar.
- Fixed missing fonts and misplaced lines in kit previews on the respawn screen.
- Restored the separator between the overall graphics preset and individual quality settings.

## 29 Dec, 00:48 — Baked lighting, two level 3 sets and Arms Race at every level (update required)

<!-- Revision 116 (026g-rev116), released 2026-12-29 00:48 UTC. -->

Start the game through the launcher to download **about 3.2 GB** from revision 115.
**Replays recorded before revision 116 no longer play.**

### Rendering

- Choose **SSAO**, **Baked AO** or **Baked DO** under **Graphics → Ambient occlusion**. You can switch during a match.
- **SSAO** keeps the original screen-space effect. **Baked AO** adds shade in corners, along walls and where objects meet, even when the object casting the shade is off screen. **Baked DO** also takes the direction of sunlight and lamps into account.
- Fixed lamp light passing through walls on several maps.
- Antialiasing now offers **FXAA**, **SMAA 1x**, **SMAA T2x** and **TAA**. With TAA you can change the 3D render scale while keeping the menus and HUD at full resolution.
- The graphics settings now include fine sun shadows, highlight smoothing, detailed reflections and wide bloom.
- Renderer optimisations are expected to reduce GPU usage by about 30%. The improvement depends on your hardware and settings.

### Gameplay

- **Military Warehouses** has been retired from the map rotation. Fixed lighting and geometry issues on several original maps.
- Smoke screens should now look the same to all players.
- The independent traders now sell two **level 3** equipment sets, **Duty “Bastion”** and **Monolith “Reliquary”**.
- **FFA: Arms Race** is now available in rooms of every equipment level.
- Fixed **Keeper of the Artifacts** failing to grant artifacts on some maps in the evening and in the rain.
- Fixed a loading issue that could hide battery charging stations in **Protective Device**.
- To fly the camera in a **PIN-protected room**, spawn in first person, open the console with `~`, enter `demorecord` and close the console.

### Interface and launcher

- Hover over a kit before spawning to see the new preview, including ammunition, pockets and artifacts.
- At the shooting range, use **Take** above **Back** to equip the weapon with your chosen attachments. Returning to the lobby no longer enlarges the inventory.
- Fixed a crash when opening settings during a match and removed unnecessary red and yellow console warnings.
- Fixed the launcher getting stuck checking the game version. Offline bot files now download only on request.

## 24 Dec, 12:53 — Artifact Hunt with bots, and a new window for making a room (update required)

<!-- Revision 115 (026g-rev115), released 2026-12-24 12:53 UTC. -->

Start the game through the launcher: it downloads the update (about 132 MB).

### Artifact Hunt with bots
- **You can play Artifact Hunt with bots now**: in New room with bots chosen, in the bot votes of public rooms and in offline mode.
- **Eight maps, all by day**: Rudnya, School, Vostok Radar Station, Chemical Plant, Tarakanovsky Fort, Mamayev Kurgan, Vector Laboratory and Cologne.
- The teams are full from the start, 6 vs 6 or 8 vs 8. You can join a room's match while it is played: a bot leaves for you, never the one with the artifact.
- **How the bots play:**
  - Until the artifact appears, they fight for the ground where it can appear. Then one or two of them go for it, not all.
  - A bot with the artifact carries it straight home and shoots back on the way. Like you, it is slower with it and can't sprint. Bots of its team go with whoever carries it, ahead and behind, and with you too when you have it.
  - When you carry it for the other team, several bots go for you, at every equipment level. They don't run after you: each heads for another place on your way home, to be there before you.
  - If you keep the artifact and don't bring it home, bots come to where you are.
  - In sudden death nobody comes back, and the bots of both teams go after those who are left.
- A public room's vote draws its four maps with bots from eight modes now, not seven, so each of the other modes comes up a little less often.

### Rooms
- **New window for making a room:** choose bots, modes, maps and weather in one place, then press **Play now** to start the match at once. It opens the way you left it last time.
- **Player vs Bots** in the match settings now opens this window with bots already chosen. The old menu is gone. A free-for-all with bots is always for 10 players.
- **Rooms with bots are 6 vs 6 or 8 vs 8**, and the teams are full from the start. 10 vs 10 with bots is no longer offered.
- **You can join a room with bots in the middle of its match:** you take the place of a bot. If you want to play alone or with friends only, set a PIN.
- **Level rooms:** a match with bots now starts at 8 vs 8.
- **The list of rooms** has three parts: open rooms, rooms with bots and rooms with a PIN. It shows how many places are free, and whether you join now or in the next match.
- If a match can't start, the room now tells you why.

### Other changes
- **Catch the Artifact:** bots now put more pressure on a player who stays in one place with the artifact, and pick it up in more places. They no longer get easier while a player is leading.
- **Coming back into a match:** when a player left a match and came back, the match could stop and jump for others who had joined in the meantime. Fixed.
- **Settings, Bindings:** "Previous reticle" and "Pump / Wind Weapon" now stand with the other weapon keys, under Combat.

### Offline mode
- **You start a match with bots in the new window here too:** New room, bots, Play now.
- **To play against bots offline, leave the launcher open** after it says the game is up to date: it then downloads the bots' files (about 726 MB, almost all of it for Artifact Hunt's maps). The first 13 MB of them are needed for every map: until they are in, there are no matches against bots offline. You can press PLAY at any time; the download goes on the next time you start the launcher.

## 23 Dec, 07:38 — Free for All with bots on four more maps (update required)

<!-- Revision 114 (026g-rev114), released 2026-12-23 07:38 UTC. -->

Start the game through the launcher: it downloads the update (about 37 MB).

### Free for All with bots
- **Bots play on four more maps now**, all by day: Close Combat, Fire Station, Military Warehouses and Station. With Experimental Pool and Training Camp, that is every map we have from S.T.A.L.K.E.R.
- You find them where the other maps are: in Player vs Bots, in the bot votes of public rooms, in private rooms with bots and in offline mode.
- **Which versions a map has** is the same with bots as without them:
  - Fire Station: all eight.
  - Military Warehouses: all but Free for all itself, so Racket, Saloon, Saloon (Winchester), Roulette, Pistols, Catch the Artifact and Arms Race.
  - Close Combat: all but Catch the Artifact and Arms Race.
  - Station: Racket only.

### Other changes
- **Close Combat and Station:** the ways out of these maps are closed. With a sprint and a jump along the outer wall you could get through it at Close Combat's north-west corner and at five places on Station's edge. Outside is open ground, on Close Combat with no way back.
- **Station:** a concrete ring that nobody could climb out of is filled in.

### Offline mode
- **To play against bots offline, leave the launcher open** after it says the game is up to date: it then downloads the bots' files for the new maps (about 245 MB). The first 19 MB of them are needed for every map: until they are in, there are no matches against bots offline. You can press PLAY at any time; the download goes on the next time you start the launcher.

Replays recorded before update 114 won’t play on this version.

## 22 Dec, 23:54 — Free for All with bots (update required)

<!-- Revision 113 (026g-rev113), released 2026-12-22 23:54 UTC. -->

Start the game through the launcher: it downloads the update (about 133 MB).

### Free for All with bots
- **You can play Free for All with bots now, in every version**: Free for all, Racket, Saloon, Saloon (Winchester), Roulette, Pistols, Catch the Artifact and Arms Race.
- **Player vs Bots:** pick the version in the mode list, then the map and the size: 8 or 10 players in all, you among them. Arms Race is on the list from equipment level 2.
- **Rooms:** the bot votes of public rooms can have it, and so can a private room with bots. Bots fill the match to 10 players.
- A public room's vote draws its four maps with bots from seven modes now, not six, so each of the other modes comes up a little less often.
- **Offline mode** has it too, in Player vs Bots and in your own rooms with bots.
- **Ten maps**: Rudnya, School, Vostok Radar Station, Chemical Plant, Tarakanovsky Fort, Mamayev Kurgan, Vector Laboratory and Cologne by day, in the evening and in rain; Experimental Pool and Training Camp by day.
- **Every bot is on its own.** It has no teammates, and it fights the other bots just as it fights you.
- **You can join a room's match while it is played.** A bot leaves for you: the one in last place, never the leader or whoever has the artifact. Once the leader is two thirds of the way to winning (20 of 30 kills), you wait in the room for the next match.
- **Catch the Artifact:** bots run for the artifact when it lies on the ground. The one who has it keeps moving away from the others and shoots whoever it meets. The others see it on the map, as you do, and go after it.
- **Arms Race:** bots climb the same ladder as you. On the last step a bot has only the battery in its hands, so it comes up from where you don't see it and strikes. The other bots back away from a player with the battery and keep shooting.
- Bots set traps here too: at most four stand at a time, and none right at a spawn point.

### How bots play
- **Leaves and tall grass hide you from bots** by how much of you they really cover, as they do from people. Trees count too. Until now a bush or grass only made a bot a little slower to notice you. Now a bot notices you late if you are well hidden and quiet. A thin bush that covers little of you doesn't help.
- **What gives you away:** shoot at a bot, hit it or come within 5 metres of it, and it sees you at once, as if you stood in the open. After any shot of yours the other bots notice you sooner too, and leaves don't keep bots from hearing you. Once a bot has seen you, a bush alone won't shake it off: stay well covered and hold your fire for about five seconds, then slip away. The bot knows where it saw you last and comes to look.
- **One bush is no fortress.** Bots remember where they saw or heard you, and for a minute a bush you fired from. There the leaves hide you less, and less again if you keep firing. Move on under cover, and you are hidden as before.
- Bots are hidden from each other the same way. All of this goes for every mode with bots, offline too.
- **Bots hear ten guns from farther away**, up to 240 m instead of 150 m, as they do other loud guns: the first nine workshop weapons and the AK-74 Tactical. This goes for every mode where these guns turn up, Faction Wars too.
- **In team matches with bots, the score counts.** The bots of a team that falls behind play better. The bots of a team that is clearly ahead aim and react worse, but they go for the objective and work together as before. The bigger the lead and the closer the end, the stronger both are; when the teams are level again, both fade. It works the same for both teams, yours and the other one, and a bot changes when it respawns. Free for All, Catch the Artifact and Arms Race don't have this.

### Other changes
- **Quests and the daily bonus count in matches against bots too**, at the normal rate: in Player vs Bots, in rooms with bots and in every version of Free for All. The daily bonus is double experience and reputation for your first three wins of the day. Play the match to its end: if you leave, you get neither. If you join a match already under way, you also need at least 3 minutes in it. In offline mode neither counts.
- **The "Find and bring batteries" quest counts the batteries you find in every match now.** Until now, from your second battery match on, it often counted only stolen ones. You also get the 5 points for finding a battery again. A battery that another player carried first still doesn't count.
- **Chemical Plant and School of update 0.21:** bots bring batteries to their own base now. On Chemical Plant they carried them to the enemy's, on School they mostly failed to put them in.
- **Pay for repeated kills.** Killing the same enemy pays for the first 10 kills, and for 2 more with each kill that enemy makes. Kills that happened at the same moment as others used to slip past this limit; now they count. It also works in Free for All, Catch the Artifact and Arms Race for the first time. Your score, the kills you see and your quests count every kill. If you are the only human in a match with bots, there is no limit.
- **Arms Race, Roulette and Faction Wars no longer give out unfinished weapons.** Since the last update, three weapons that are not in the game yet could turn up there. The two Faction Wars meetings this changed have their earlier guns back.
- **Two spawn points are gone** from Free for All, Catch the Artifact and Arms Race: one on Training Camp, high up, with no way down that didn't hurt, and one on a closed roof on Vostok Radar Station.
- **Faction Wars:** bots pump the Tikhar now, so its shots no longer get weaker and weaker.

### Offline mode
- **Offline bots are as strong as online ones now.** Until now they were weaker.
- **To play against bots offline, leave the launcher open** after it says the game is up to date: it then downloads the bots' new files (about 950 MB). The first 15 MB of them are needed for every map: until they are in, there are no matches against bots offline. The new maps of Free for All come last, and so do Chemical Plant and School of update 0.21, whose files are new. You can press PLAY at any time; the download goes on the next time you start the launcher.

Replays recorded before update 113 won’t play on this version.

## 22 Dec, 04:36 — Two new workshop guns, and new materials for the first nine (update required)

<!-- Revision 112 (026g-rev112), released 2026-12-22 04:36 UTC. -->

Start the game through the launcher: it downloads the update (about 610 MB).

- **New: the Tikhar, an air rifle that fires steel balls** (level 2). It is nearly silent and holds 8 rounds.
  - Every shot uses air. **Hold the reload key to pump it**; a short press reloads as usual.
  - With less air the ball flies slower and does less damage. At full pressure: damage 72, armour penetration 40.
- **New: the Helsing, a crossbow with an 8-bolt drum** (level 3). It is nearly silent, and its bolts fly in an arc.
  - Damage 118, armour penetration 52.
- Both shoot through thin sheet metal, with part of the damage left. Each has a round of its own.
- **The nine earlier workshop weapons look better**: new materials and sharper textures, on their sights, mounts and shells too.
- A bullet that goes through a wall and then through a player no longer gets its damage back for the next player behind. This is for every gun.

Replays recorded before update 112 won’t play on this version.

## 21 Dec, 23:56 — Bots: Vostok's electric anomaly, and bushes in Research

<!-- A server update on revision 111 (no new revision, no game update), released 2026-12-21 23:56 UTC. -->

- **On Vostok Radar Station, bots no longer walk into the electric anomaly at the transformer and die there.** A bot that wants something inside it stops at its edge, waits for the discharge and goes in right after it. A bot that stands still at that edge for up to 20 seconds is waiting, not stuck.
- **In Research, bots no longer see you through bushes**, as in the other modes.
- No game update. The launcher downloads a small update of the game folder (about 36 MB) for offline mode. If you play against bots offline, leave the launcher open after it says the game is up to date: it then downloads the bots' new files (about 84 MB). Until they are in, Vostok Radar Station is missing from Player vs Bots offline.

## 20 Dec, 13:47 — TODO: the owner's words (update required)

<!-- Revision 111 (026g-rev111), released 2026-12-20 13:47 UTC. To be worded for players; what it shipped: -->

- TODO: #4337 re-kit tables: keep both sides' rows at a merge
- TODO: #4339 Patches 104-107, 109, 110: Dropbox addresses
- TODO: #4349 Bring the shooting range desk, London bots, mouse controls and shader fixes to main
- TODO: #4374 Share the lobby weapon controls and prepare range loadouts during play
- TODO: #4382 Record the shooting range artefact timings in maps.tsv
- TODO: #4384 Preserve the 20 unchanged mono shot files in the Metro pack receipt
- TODO: #4392 Show the shooting range minimap on the Maps page

## 19 Dec, 22:03 — Workshop weapons: casings, live rounds and a single-shot Valve (update required)

<!-- Revision 110 (026g-rev110), released 2026-12-19 22:03 UTC. -->

Start the game through the launcher: it downloads the update (about 89 MB).

- **You see the casings and the rounds on all nine workshop weapons.** Spent cases fly out as you shoot. The Valve, the Revolver and the Ashot Duplet throw theirs out when you reload.
- **The Valve is a single-shot rifle now.** It holds 1 round instead of 5, and you load a fresh one by hand after each shot.
  - Reload: 2.0 s (was 3.1 s).
  - Damage: 124 (was 118). Armour penetration: 56 (was 53).
  - Weight: 3.8 kg (was 4.6 kg), and it no longer slows you down (was −2%).
  - Aiming: 0.28 s (was 0.31 s). Base spread: 0.05 (was 0.07).
  - A Valve that rolled a chambering bonus has the same grade of weapon weight instead.
- **The Ashot Duplet fires both barrels at the same instant** in its second fire mode. You see which shells are live and which are spent, and its sight tilts with the barrels when you open it.
- **The Shambler’s drum turns** with every shot and is loaded shell by shell. It no longer locks up on the last shell when you shoot fast.
- **The Revolver shows live and spent rounds.** On a reload the spent ones fall out and a speedloader brings the new ones.
- **The Bastard has new shot sounds**, for you and for the others.
- **Reload sounds of all nine play in time with the animation**; before, they came late. The Kalash, the Bulldog and the Valve have fuller shots in your own hands.
- The **Reflex collimator** has worn glass.

Replays recorded before update 110 won’t play on this version.

## 19 Dec, 11:31 — Shooting range (update required)

<!-- Revision 109 (026g-rev109), released 2026-12-19 11:31 UTC. -->

Start the game through the launcher: it downloads the update (about 370 MB).

- **New: a shooting range.** Try any weapon before you buy it, or check how your own gun shoots. You are alone on the range with eight targets that stand, crouch and walk. They never shoot back.
- **How to get there.** Right-click a weapon in your inventory, your kit or the shop (locked ones too) and choose **Go to shooting range**. The window of an owned weapon's attachments has the same button.
- **Try attachments you don't own.** Before you go, fit any attachment that suits the weapon and pick the ammunition. The weapon at the workbench shows each change. Nothing is bought, and your own weapon stays as it is. **Reset** goes back to the start.
- **The targets wear real armour**, the same as bots of your weapon's level, so you see how many shots it takes. A target you kill is back in about 3 seconds.
- The range runs on your own computer, so nobody else's connection matters. It gives no experience or silver and does not count in your statistics. It works in offline mode too.
- Leave your room, the queue or your squad first: the range does not open from there. To come back to the lobby, leave the match from the menu.

Replays recorded before update 109 won’t play on this version.

## 19 Dec, 01:56 — Game update 108 (update required)

<!-- Revision 108 (026g-rev108), released 2026-12-19 01:56 UTC. -->

### London
- In London 0.32 and 0.42, the garage under the Gherkin is now a radioactive cavern. Search the six bodies for Sponge and Onyx. The calcite formations provide cover.
- The damaged lift shaft lets shots and grenades pass between the basement and the second floor. Watch for radiation near the lift doors upstairs.

### Artefacts
- **Sponge II** (tier V). With this skill, anyone can pick up your Sponge where it lands, including the enemy. Each throw leaves 70% of its remaining charge. Lower charge slows toxin recovery and makes the cloud weaker and shorter-lived. The Pilgrim container recharges it.
- **Rattle II** (tier V) lets you sprint across bear traps while Rattle is active. The traps stay armed.
- **Cascade** now shares Rattle and Rattle II with teammates within 6 m when you activate it. Coil also pulses around those teammates. Overlapping pulses hit each target once.

### Weapons
- Press **N** to toggle double-barrel fire on the TOZ-34, TOZ-66 or MP-27M Lancaster. Two circles on the HUD indicate this mode. With one shell left, you can still fire it.
- The **KS-23M** gets a free 23×75R slug. It fires one projectile for 196 damage up to 14 m, falling to 98 at 28 m. Smallshot remains the default. Hold **Alt** to see how the selected round changes the gun’s stats.
- Corrected the stats shown on all nine workshop weapon cards.

### Lobby and fixes
- Each faction in **Faction Wars** has its own camouflage across both roles and all equipment levels.
- Reworked lighting and shadows in **Room**, brightened the weapon at the workbench and cleared the fern from the aisle in **Chapel**.
- Weapon and armour skins in match and stash rewards now carry a **Skin** label.
- Occlusion culling now lists **Fast** on the left and **Accurate** on the right. Your saved setting stays the same.
- Fixed a crash when leaving a match with an active Sponge cloud.

Replays recorded before update 108 won’t play on this version.

## 18 Dec, 23:05 — hands sit right on the guns (update required)

Start the game through the launcher: it downloads the update (about 37 MB).

- **Hands and fingers hold the gun where they should**, in the lobby and in a match, on the Franchi SPAS-12, Fort-401, Benelli M4 Super 90, AK-74 Tactical, CZ 75 and PM.
- **The same for the new workshop weapons**: Bulldog, Sammy, Bastard, Valve, Shambler, Ashot Duplet, Stallion and the revolver.
- Nothing else about these guns changed: damage, recoil and range are the same.

## 18 Dec, 19:18 — the new weapons sound right (update required)

Start the game through the launcher: it downloads the update (about 130 MB).

- **The nine new weapons play their own shots.** Until now they played the AK-74U's.
- **Their shots are heard as far as any other gun's.** Until now others heard them clearly only from 20 m; bots hear them from as far as other guns too.
- **They have their own icons in the kill feed.** Until now they showed other guns': the Bastard an MP-27M shotgun, for one.

## 18 Dec, 17:50 — nine new weapons and four sights (update required)

Start the game through the launcher: it downloads the update (about 745 MB).

- **Nine new weapons**, handmade or rebuilt in workshops:
  - Kalash, assault rifle, 5.45x39
  - Bulldog, bullpup assault rifle, 5.45x39
  - Sammy, assault rifle, 7.62x39, with single, burst and automatic fire
  - Bastard, submachine gun, 9x19
  - Valve, bolt-action sniper rifle, 7.62x54
  - Shambler, self-loading shotgun, 12 gauge, with a revolving drum
  - Ashot Duplet, over-under shotgun, 12 gauge, fires one barrel or both at once
  - Stallion, pistol, .45 ACP
  - Revolver, .357 Magnum
- **The rounds you see are the rounds you have.** On these weapons the magazine, drum or cylinder empties as you shoot.
- **Four new sights for these weapons:** Reflex collimator, Closed Reflex collimator, PO optical sight (x4) and Heavy optical sight (x6). Not every sight fits every weapon.
- Offline mode has the new weapons too.

## 18 Dec, 16:10 — two new modes against bots (update required)

Start the game through the launcher: it downloads the update (83 MB).

- **Player vs Bots has two more modes: Protective Device: chargers (timed batteries) and Research.** Both are played with bots on your side and against you, by day, in the evening and in rain, on Rudnya, School, Vostok Radar Station, Chemical Plant, Tarakanovsky Fort, Mamayev Kurgan, Vector Laboratory and Cologne.
- Pick either one in the mode list of the Player vs Bots panel. They can also come up in the bot votes of public rooms, and a private room with bots can have them.
- In Research, one bot captures a unit while another covers the way the enemy comes from. They may come back to defend a unit that is attacked, and they count on you when you are capturing one.
- **Bots are stronger.** They have about twice as many skill points, at every equipment level. Their rifle and SMG bullets used to fly slightly wide of the target; that is fixed. They carry more medicine, their arms and legs are harder to break, and they throw grenades farther.
- Bots shoot their own teammates less often and get stuck a little less.
- On School and Tarakanovsky Fort, one team's bots did not know where the enemy leaves its spawn. Now they do (on the Fort, in the battery modes).
- A bot carrying a battery could freeze at its base on Cologne. Fixed.
- Offline mode: start the launcher once more if you updated before 16:27; it downloads a new offline program that works with this update.

## 18 Dec, 11:51 — Game update 103 (update required)

<!-- Revision 103 (026g-rev103), released 2026-12-18 11:51 UTC. -->

### Lobby
- **Chapel** is the fifth lobby. Click **Lobby** in the top left to select it. The game remembers your choice. In a squad, everyone sees the leader’s lobby.

### Weapon skins
- **The Pilgrim** for the ASh-12.
- Four skins in the **Catland** collection feature illustrations by Louis Wain.
  - FN FNC — **Love, Myself**
  - AS Val — **The Duet**
  - FAMAS — **Till Morning**
  - H&K MP7 — **Love Set**

### Artefacts
- **Vostok Radar Station** — The Electra by the transformer now gives **Coil** in place of Spring on v0.11 and v0.21. We also added this anomaly to every mode on v0.26. The first Coil appears after one minute.
- **School** (v0.21 and v0.26) — The stalactite anomaly now gives **Sponge** in place of Spring. You can still find Onyx there.
- **Chemical Plant** (v0.11, v0.21 and v0.26) — You can now find **Rattle** in the toxic moss alongside Onyx and Spring.

Replays recorded before update 103 won’t play on this version.

## 18 Dec, 05:48 — Game update 102 (update required)

<!-- Revision 102 (026g-rev102), released 2026-12-18 05:48 UTC. -->

### Weapons and attachments
- Fit magazines, stocks, forends, pistol grips and charging handles just like scopes. One copy of a part works on every compatible gun. Your gun keeps its condition, rolls, paint and place in your loadouts.
- We converted existing weapon variants to the original guns with their parts fitted. If you owned a PPSh-41 “Drum”, look for a PPSh with the 71-round drum attached.
- Magazine cards compare capacity and reload time with the standard magazine. The workbench shows tactical and empty reload times in seconds.
- New skin for the H&K 416A5 — **Red Dusk**.
- Aligned the AKM’s iron sights and fixed the PP-91 Kedr flipping behind your shoulder when switching weapons.

### Faction Wars
- Both faction emblems appear on the **Protective Device: Faction Wars** voting card. The winning pair stays on the sides shown.
- At each equipment level, your faction wears the same uniform against every opponent. Look for grey fabric on Scavengers, black leather on Black Market and green camouflage on the Renaissance Army. Fringe Settlers keep their original colours.
- Faction badges appear on vests and helmets that take decals. The two kits are now called **Attack** and **Support**. Each has its own backpack, and issued guns come with compatible attachments.
- Everyone gets full **Athlete** and **Packrat** for the match. That’s 5 kg more carrying capacity and a 15% smaller movement penalty from weight. Ranks you already have don’t stack.

### Rooms and lobby
- After an AFK kick, you can rejoin an existing room through **Play** or the room list. You can rejoin the current match if it still accepts players.
- Game modes appear in the same order on both rows of the map vote.
- Pressing Enter in chat no longer joins a room.
- Scrolling through attachments no longer leaves the **Confirm** button over the slots. Helmets with one decal slot have a smaller panel.
- Players at levels 100–105 have larger badges in the lobby.

### Artefacts and sound
- **Sense of Nature** lets you hear new artefacts across the full 75 m range. The sound comes from the spot where the artefact appeared, even as you turn.
- **Gifts of Nature** makes waiting artefacts flash every 8 seconds, up from 6.
- Long rolls of thunder are about a third as frequent.

### Graphics and maps
- **Occlusion culling** now uses arrows like Distance detail. High and Ultra select **Accurate**. Choosing **Fast** on either switches the preset to Custom.
- Less shimmer on thin branches and moving shadows. Less dark banding on walls seen through high-powered scopes.
- Fixed a see-through patch of floor under a factory window on **Chemical Plant** (v0.21).

Replays recorded before update 102 won’t play on this version.

## 17 Dec, 15:45 — TODO: the owner's words (update required)

<!-- Revision 101 (026g-rev101), released 2026-12-17 15:45 UTC. To be worded for players; what it shipped: -->

- TODO: #4127 Arena limit: the next 64 KiB
- TODO: #4116 Screen factors refreshed over five frames, not one
- TODO: #4117 Hold idle texture-streaming launches (50 ms)
- TODO: #4118 Shadow cull and surface clear: once a model
- TODO: #4119 Resources thread wakes for what it must create
- TODO: #4120 GJK capsule support: no idiv or x87 chain, same bits
- TODO: #4121 Cheaper field writes in world captures
- TODO: #4122 Geometry share: hash buffers once, no table scans
- TODO: #4123 HUD: write display properties only when they change
- TODO: #4125 Bake starts: 2 ms a frame in a match, one Flush
- TODO: #4126 Particles: no calls to the actions' empty updates
- TODO: #4128 Patch 403: sweeps skip rotation math on identity bases
- TODO: #4131 Patch 404: sweeps stop past the closest hit
- TODO: #4132 Pixel textures bound in runs of slots, no memset
- TODO: #4133 Controller sweep caches: no division per slot
- TODO: #4134 Logic tick started just in time: fresher input, same fps
- TODO: #4135 Patch 408: cheaper weapon re-activation on world loads
- TODO: #4137 Patch 385: emission pass test without a Rust entry
- TODO: #4138 Voice worker: wake on its buffers, not every 5 ms
- TODO: #4141 Just-in-time tick: off unless asked for
- TODO: #4142 Hi-Z: nothing missing when stepping out from a corner
- TODO: #4148 checks.tsv: one sweep-toi row
- TODO: #4147 Patch 85: re-use untaken drop guns, 3x fewer cooks
- TODO: #4149 Join freeze: a frame makes resources for 2 ms
- TODO: #4150 Rust hook entries: 78 ns to 16 ns each
- TODO: #4151 Hi-Z: the rule's hooks cost a fifth of what they did
- TODO: #4152 Graphics option: occlusion culling Accurate or Fast
- TODO: #4153 Checks: deserialize guards and weapon kit run again
- TODO: #4154 Late joins: a game that keeps newcomers out is waited for no more
- TODO: #4139 Content build: compare in bounded memory, retired maps are no match change
- TODO: #4140 Protective device: Faction Wars
- TODO: #4156 Hi-Z: a slope is no gap, steps for high frame rates
- TODO: #4158 sweep-toi check: capsules at 53/64-bit x87
- TODO: #4160 White Falcon: AK-74 skin study
- TODO: #4162 AK-74: recoil restarts after 150 ms
- TODO: #4163 Checks: message check and receipts run again
- TODO: #4164 Pilgrim set: no extra artifact container
- TODO: #4155 Long thunder of 0.20e
- TODO: #4161 Quick slot: one artefact power number
- TODO: #4165 Alpha brick hit
- TODO: #4159 v0.21 maps: artefacts respawn at every try
- TODO: #4157 Artefact tree: Sense of Nature and Gifts of Nature
- TODO: #4130 One decal on a helmet
- TODO: #4124 0.69 parts: forends, grips, handles, magazines, stocks
- TODO: #4166 Patch 413: resource arenas at their floor
- TODO: #4167 Spawns never inside a body
- TODO: #4168 Retired items out of the dictionary
- TODO: #4169 Free ammo: choose a round, never buy it
- TODO: #4171 Patch 45: the bench table's source matches its section again
- TODO: #4172 weapon-modules@81: no file another pack makes
- TODO: #4173 Parts: the content build passes
- TODO: #4174 Local clients: wait longer for the debug server
- TODO: #4175 Brick hit out until its particle loads
- TODO: #4176 Alpha brick hit, fixed
- TODO: #4177 Offline mode: the bots' map keys on i686 Windows are Linux's (0 of 16 maps offered since rev 97)
- TODO: #4178 PPSh: one gun, the Drum a form
- TODO: #4179 Gifts of Nature: every 6 s, a little stronger
- TODO: #4180 Brick hit out again
- TODO: #4181 Faction emblem on Tab, white Faction Wars tag
- TODO: #4182 Alpha brick hit, dust fixed
- TODO: #4183 Ammo window: no storage, no cost
- TODO: #4184 PPSh: the drum a plain magazine, the Drum retired
- TODO: #4185 Faction Wars: speed +3 % and full armour bonuses
- TODO: #4186 Factions on the Tab list
- TODO: #4187 Drop the retired Drum's config

## 16 Dec, 15:46 — TODO: the owner's words (update required)

<!-- Revision 100 (026g-rev100), released 2026-12-16 15:46 UTC. To be worded for players; what it shipped: -->

- TODO: #4085 Keep reticle settings on painted weapons and isolate their rendering
- TODO: #4088 Extend levels to 105, fix reticle crashes and group speedruns across weather
- TODO: #4089 Restore the starter bonus in test data and update player profile assertions
- TODO: #4090 Add the modular AK-74, paired reloads, shop bipods and scrolling attachment slots
- TODO: #4091 Keep Alt comparisons steady and convert Snow-20 into Sniper skins
- TODO: #4094 Share the AK-74’s Leupold V2 x6 across compatible game models
- TODO: #4096 Restore solid black crosshairs on Aperture x3 and other affected scopes
- TODO: #4098 Enable Leupold V2 x6 on the Saiga-12K, Saiga-12S and painted variants
- TODO: #4100 Chemical Plant v0.11 in day, evening and rain with side-building spawns and bot support
- TODO: #4101 Use existing bot layouts on School and Chemical Plant v0.21 in every weather

## 16 Dec, 09:20 — TODO: the owner's words (update required)

<!-- Revision 99 (026g-rev99), released 2026-12-16 09:20 UTC. To be worded for players; what it shipped: -->

- TODO: #4047 Changelog: revision 98
- TODO: #4058 Give level 6 bots their own Hunter and Renaissance Army kits
- TODO: #4061 Offer daytime Blackout in bot votes, private rooms and Player vs Bots
- TODO: #4062 Offer all 72 weather and mode choices on the original bot maps
- TODO: #4064 Enable Vostok v0.11 in bot votes, rooms and Player vs Bots
- TODO: #4067 Rebalance equipment and fight pacing at levels 1–6 and 7–10
- TODO: #2760 Collimator reticle choice: pattern, size, colour and brightness
- TODO: #4068 Stop shadowed point lights from flashing in the lobby and matches
- TODO: #4070 Show equipment set progress and simplify the 0.26g lobby
- TODO: #4071 Give the VSSK a 2.9-second tactical reload
- TODO: #4072 Extend antitoxin to 20 seconds at the same recovery rate
- TODO: #4073 Use three equipment levels with equal match pay, level-based drops and ammo upgrades
- TODO: #4074 Mix lobby idle motions with quiet pauses and a shared standing pose
- TODO: #4075 Raise level 1 Army back protection to 70
- TODO: #4077 Match vest protection to visible armor and standardize Biker, Survivor and Loner
- TODO: #4078 Show OFFLINE startup in the launcher and fix the rejected game argument
- TODO: #4079 Refresh the server network range table for the release
- TODO: #4076 Fix manifest order and the reticle texture config for the 0.26g build

## 15 Dec, 09:35 — Game update 98 (update required)

<!-- Revision 98 (026g-rev98), released 2026-12-15 09:35 UTC. -->

### General
* Right-click the RPD to attach or remove its bipod.
* Weapon card (Alt): shows how far each gun's shot is heard.
* L85A2: its shot is heard as far as other guns'.

### Artifacts
* New artefact: **Coil** (Keeper skill only for now). Activated, it disables every artefact within 10 m, your own too. While carried, artefacts around it work 10% weaker.
* New skill **Coil II**: the weakening only hits enemies.
* **Sponge**: Its cloud hits every body part and kills in 2.5 s, and no isolation protects against it.
* **Rattle**: while you carry it, your steps are heard 15% less far. It stacks with quiet steps.
* **Courier** moved to skill row III.

### Graphics
- No walls or trees missing for a frame when turning past a corner.
- Anti-aliasing (TAA): the held weapon stays steady while turning, and thin branches while walking.
- No white specks in grass below High post-processing.
- Vostok Radar Station (v0.11): god rays and lamp cones as in 0.11e, and no shade stuck to the screen.

### Fixes
- Shots are heard on time, including from off screen.
- Lobby: guns cast their whole shadow.
- Offline mode should work now.

## 14 Dec, 12:01 — Game update 97 (update required)

<!-- Revision 97 (026g-rev97), released 2026-12-14 12:01 UTC. -->

### General
* Offline mode to play against bots without the server being online.
* **Vostok Radar Station (v0.11)**: day, evening and rain variations, as close to the alpha looks as possible.
* New artefacts, Sponge and Rattle, for now given only by the **Keeper** skill.
* Public rooms now offer playing against bots through votes and allow starting matches alone. Matches then start 5vs5 filled with bots, as new players join bots are removed.
* Permanent level rooms: levels 6, 10 and 15.
* Everything in the game folder: your settings and data now live in **game\user**, copied over from Documents.

### Weapons and balance
- All pistols are buffed and have unique recoil.
- All pistol holding animations are improved.
* Changed recoil of M4A1 and G3SG/1.
- Stopping power roll: it now adds +4/+6/+8 points instead of multiplying.
- Fixed **Brothers in Arms** perk not working properly
- Oxygen tanks: can now roll the backpacks' modifiers: backpedal speed, explosion damage, back armour and ammo crate refill time.

### Fixes
- No stray gunshot sounds from dying players.
- Teammates' grenade markers show the right grenade.
- v0.21 maps: batteries and artefacts no longer buried.
- Scopes: dropping a scope on a weapon in the Attachments window shows it right away.
- The weapon at high frame rates: it no longer jumps around.
- The lobby: selling duplicates no longer freezes it.

### Graphics and performance
- Sharper anti-aliasing (TAA): finer detail at 125% and 150% render scale, less shimmer on characters, and no ghosting when turning.
- Less texture pop-in after camera cuts.
- Smoother performance: dozens of small speed-ups in sound, physics, particles and the lobby.

## 13 Dec, 06:10 — TODO: the owner's words (update required)

<!-- Revision 96 (026g-rev96), released 2026-12-13 06:10 UTC. To be worded for players; what it shipped: -->

- TODO: #3794 Self-test: the screen-extent edit (0x1590AA) is no INSTALLS row
- TODO: #3778 Release 96: one compact resources.db, old patches retired, unused content left out, lean patches
- TODO: #3811 build-zip: no required patch over a base of the release's own revision
- TODO: #3815 release: cached file sizes read through the base's cache link
- TODO: #3817 build-server-db: the release's own base needs no patches-server copy yet
- TODO: #3818 release: the swap's check asks /patches?base=<n> over a base

## 13 Dec, 00:42 — TODO: the owner's words (update required)

<!-- Revision 95 (026g-rev95), released 2026-12-13 00:42 UTC. To be worded for players; what it shipped: -->

- TODO: #3776 Track the six resource-porter pipelines on v0.10b
- TODO: #3782 Patch 385: what is held in first person glows where it is drawn
- TODO: #3781 Hand-painted paints: text reads right in the game (engine's left-handed frame)
- TODO: #3786 PvB drops: item levels 12, 13 and 14 at 40/40/20
- TODO: #3780 Index server item parameters once for shop, loadout and reward lookups
- TODO: #3641 Patch 358: a config key's CRC seed without its bit-by-bit reverse
- TODO: #3732 Patch 382 hashes archive paths four bytes at a time
- TODO: #3735 Patch 356: a static surface's UV records two vertices at a time
- TODO: #3736 Patch 357: the streaming factor's ratio by selection, not a full sort
- TODO: #3741 Patch 297: the turbulence's three noise axes share each octave's lattice
- TODO: #3777 Patch 381 builds Vorbis decoder words in one pass
- TODO: #3779 Reuse the projected surface extent instead of calling pow(x, 1)
- TODO: #3787 Let TAA follow idle animation with a stationary camera
- TODO: #3788 Add five Rising Sun appearances and the Five More Minutes crab dance
- TODO: #3791 Add the Bundeswehr 35 L backpack as a lightweight level 10 item
- TODO: #3792 Draw first-person scope reticles once after distortion
- TODO: #3793 Record the Bundeswehr backpack for replay compatibility

## 12 Dec, 07:15 — TODO: the owner's words (update required)

<!-- Revision 94 (026g-rev94), released 2026-12-12 07:15 UTC. To be worded for players; what it shipped: -->

- TODO: #3637 bots: the bot refactor's Phase 2, P2.1-P2.10 (tests out of the big files, imports by name; no behaviour change)
- TODO: #3638 Quick slot: a restoring artefact's power climbs as it comes back
- TODO: #3112 World check harness: a stack as large as the game's thread has
- TODO: #2955 vostok-anomalies: the modes generator's maps_dict count as its list has it
- TODO: #2341 build-content: every item with a ui_desc has the card keys the client reads at its start
- TODO: #3591 Shorten the engine startup CPU frequency sample
- TODO: #3710 Sights: every reticle at the screen's centre by the game's own alignment (Kriss Vector's Walther, Remington 700's Leupold)
- TODO: #3718 Upgrade bench: the reload parts a gun's idle parks are not drawn
- TODO: #3727 Patch 376: no Scaleform AMP server (no per-frame step on the render thread)
- TODO: #3728 Patch 137: the statistics' two texture pool sums only while the statistics are drawn
- TODO: #3716 Patch 372: a world's load without the items dictionary lookup
- TODO: #3724 The players' overlap check reads the teams and the distance first (patch 371)
- TODO: #3726 Patch 240: the AO stage's position pass only for a frame that reads it
- TODO: #3729 Patch 224: the opaque forward stage never copies the scene
- TODO: #3730 Engine stacks: the task pool's threads 1 MiB, named threads keep 2 MiB (#3617)
- TODO: #3731 Patch 355: the cook's room keeps 24 MiB; three fixed arenas made in the rest (80 MiB of address space)
- TODO: #3745 Patch 379: the archives' file tables in the multithreaded arena
- TODO: #3749 Patch 326: the shadow cache's question answered from the caster
- TODO: #3751 Patch 137: clear_streaming frees the records and proxies it drops; the update finds the records in their pool
- TODO: #3753 Add Ariadne to the ASh-12 appearances
- TODO: #3754 Patch 378: the menus' bitmaps and the hud's minimaps decoded when first drawn
- TODO: #3757 TOZ-34 "Lefty": a hand-painted paint (3364), and painted.py for any weapon
- TODO: #3759 Палессе · Three animal finishes across four level 15 models
- TODO: #3760 PKP “One Short” · An Odesa cannery on the night shift
- TODO: #3761 Five raven appearances and First Tide for six level 15 models
- TODO: #3762 Рэшта · Small Change for the NeoStead 2000
- TODO: #3763 bot-map-keys: re-recorded; #3576 moved tactics.rs's tests out (pure move), which moves SRC_TACTICS, no built tactics change
- TODO: #3764 After Hours · The Last Bar, Route Zero and On Hold
- TODO: #3747 re-kit: the login menu's movies and the movie cook's delete
- TODO: #3767 VSS "Firebird": a hand-painted paint (3390) with a glow
- TODO: #3639 resources-db: CRC-32 of archive files with crc32fast
- TODO: #3640 resources-db: index an archive's files with one tree descent each
- TODO: #3737 Replays: one pass to the clock note, key frame offsets taken while writing
- TODO: #3738 mapdata: read map geometry straight from its packed records
- TODO: #3742 bots: build the route index from each table's sorted runs
- TODO: #3740 Maps and modes: the lobby names and draws them from data, no maps_dict counts
- TODO: #3739 mapdata: write built arrays in batches, digest whole words
- TODO: #3743 bots: ordered slab tests for sight rays that cannot meet a NaN
- TODO: #3765 The Ferryman's Toll · A TOZ-34 appearance with a moonlit river
- TODO: #3771 Speed up resource listings and cut packing memory by a third
- TODO: #3733 Patch 360: renderer::sort_models in the same order, its keys read once, no call per compare (#3622)
- TODO: #3772 Reuse archive index memory during client startup
- TODO: #3770 Self-test: patch 355's cook room size is a deliberate game write

## 11 Dec, 15:28 — TODO: the owner's words (update required)

<!-- Revision 93 (026g-rev93), released 2026-12-11 15:28 UTC. To be worded for players; what it shipped: -->

- TODO: #3543 Patch 349: the combined skin's name says each worn item's model (a piece's own camouflage draws another)
- TODO: #3544 Quick-key checks: run the game's own bindings and walk (hold-keys, quick-slot-activity)
- TODO: #3550 Patch 70: a baked texture is never streamed from a file that is not there
- TODO: #3509 Remove capture_rig.py, a stray copy of capture.py from #3493
- TODO: #3553 Wiki formulas: no "null" in a card's result (Fall, Overdose, Zones)
- TODO: #3541 bots: refactor Phase 1, one mode seam (ModeRules, has_homes split, mode keys, HUD ledger; no behaviour change)
- TODO: #3507 Patch 349: Reduce input lag with either renderer (0.69d0's Minimize input lag)
- TODO: #3545 Patch 326 notes: stack depth, replay equality and timing
- TODO: #3555 capture: the test's waiting pose has its burst step (the patches crate's tests compile again)
- TODO: #3551 A resync's clock margin is its line's own, not 100 ms for every line
- TODO: #3556 bots: the goal check's crossing test keeps its walk with the zones on all match shut, per start region
- TODO: #3554 Antialiasing: the "2xTAA" choice is named "TAA"
- TODO: #3552 Fast captures: session games, rests ended by events, the runner's capture class
- TODO: #3547 Design note: clocks stay synchronous; a late input is bound by its game's own line
- TODO: #3546 re-kit: the tracer slot of the bullet manager's engine (0.26g); 0.69's clock steering, controller tick and melee hit
- TODO: #3558 Late inputs measured against a bound, not acted on
- TODO: #3563 Settings: Reduce input lag with either renderer, a row of the Graphics tab
- TODO: #3561 Patch 351: an own input after a long frame goes on the current tick and is sent
- TODO: #3565 No vignette on match maps: the shade at the top of the picture no longer moves over the walls
- TODO: #3562 Note: resyncs after line loss, and a history deep enough to put a game right
- TODO: #3564 Patch 353: a game keeps 21 states of its world, a second, not 11
- TODO: #3566 Patch 354: a late relay is played at its tick while the game keeps a state before it
- TODO: #3567 VSSK Vychlop: penetration 0.72, VPS x1.1 (VPS as armour took it before the armour rolls were lowered)
- TODO: #3578 The PT's bonuses on its card; Alt with the kit's round
- TODO: #3580 Weapons roll stopping power +12/+15/+18 %; the formulas page shows what it does
- TODO: #3579 12.7x54 PT: chambering speed +50 %, muzzle speed 540 m/s
- TODO: #3582 Pierces row with the weapon's wall penetration roll, computed by the lobby
- TODO: #3430 Bot maps: a query's parts and faces in the order of their content, not the trees'
- TODO: #3583 bots: a route search's open list comes from a thread-local pool, cleared, and goes back when the search ends
- TODO: #3584 Add optional 3D supersampling with native-resolution HUD
- TODO: #3585 mapdata: built-keys.tsv re-recorded (#3521, #3535 and #3556 move SRC_TACTICS with match-time code; no built tactics file changes)
- TODO: #3586 Read packed animation fields in contiguous windows
- TODO: #3587 Port Close Combat for Free for All with 50 spawn points
- TODO: #3588 Supply the Close Combat overhead render for the release website
- TODO: #3589 M4A1 adds 0.7 dispersion per shot
- TODO: #3435 Bot maps: memo jobs keyed by what they read (read-set keys)
- TODO: #3592 simulation_changes: one next row
- TODO: #3621 Revert #3430 and #3435 for release 93 (re-merged after it)

## 11 Dec, 06:01 — TODO: the owner's words (update required)

<!-- Revision 92 (026g-rev92), released 2026-12-11 06:01 UTC. To be worded for players; what it shipped: -->

- TODO: #3514 temporal-aa@7: what is drawn over the world without depth is not smeared
- TODO: #3517 SOCOM 16: hip-fire spread as the Vychlop's (multiplier 4)
- TODO: #3518 SOCOM 16: recoil as the SCAR-H's
- TODO: #3516 Camouflage atlas: real names and Ivan's pictures for 42 camouflages (camo-atlas@16)
- TODO: #3519 Wiki: the formulas page's last six cards fill again; item lists in proportion; the calculator's open list is opaque
- TODO: #3520 temporal-aa@8: 2xTAA as sharp as revision 90, still steady in motion
- TODO: #3521 Bots: goal loops, Cut searches, stuck walk links, human lanes (bot-fix branch into main)
- TODO: #3522 build-content: the SOCOM 16's hip-fire factor may be a float, as the M4A1's
- TODO: #3533 bots tests: the collect scenario checks the take's ask of the drive (press_on_meet), not a press of the play's own
- TODO: #3535 bots: refactor Phase 0, proof gates and safety net (no behaviour change)

## 10 Dec, 06:38 — TODO: the owner's words (update required)

<!-- Revision 91 (026g-rev91), released 2026-12-10 06:38 UTC. To be worded for players; what it shipped: -->

- TODO: #3450 Players page: the favourite weapon's icon in the game
- TODO: #3451 Weapon rolls: stopping power +6/+7/+8 % in place of damage
- TODO: #3452 Weapon rolls: wall penetration +8/+9/+10 % in place of armour penetration (patch 317)
- TODO: #3458 Pain into the head x1.5
- TODO: #3455 The oxygen tank never takes a quick key
- TODO: #3454 Patch 318: a match's world keeps 512 input events and 128 inputs a place, not 27
- TODO: #3462 Trousers roll stamina loss from hits -15/-20/-25 %
- TODO: #3457 Sun shadows: no dither that changes at every step; cascade rims mixed (patch 341, pack sun-shadow@1)
- TODO: #3464 simulation_changes.tsv: one next row
- TODO: #3463 12.7x54 PT: a support round (wall penetration +30 %, stamina damage x2, chambering 25 % faster; patch 342)
- TODO: #3466 Calculator: a kept state that names a retired item no longer breaks the page
- TODO: #3468 Armour cards by zone: a line a zone where a piece's zones differ
- TODO: #3469 Admin page: its own links, flat tabs, readable game logs
- TODO: #3470 Admin page: sign-ups a table, short hashes
- TODO: #3471 File check: every match also checks its two Flash movies
- TODO: #3472 Executable report: the hash is told whatever the file's size
- TODO: #3456 Patch 319: a join of the engine's tasks that cannot return while a task of the list runs
- TODO: #3460 Patch 343: the view depth in 32 bits; the occlusion's bands no longer slide over walls as the camera turns
- TODO: #3465 Wiki: a formulas page
- TODO: #3483 Armour rolls +1/+2/+3, back armour rolls +4/+5/+6
- TODO: #3476 Potent Painkiller: time only, +2.5 s a rank, no protection
- TODO: #3479 Oxygen packs: their weight limit and energy cost bonuses count in a match
- TODO: #3486 Wiki formulas: numbers from their sources, held to the exe patches
- TODO: #3488 Wiki formulas: aim, breath and sway apart, one name a slot, steps in plain numbers
- TODO: #1777 Exe: no section both writable and executable (.srpx code, .srpxd data)
- TODO: #3485 Player icons: a frame's moves set on the movie's markers, no ActionScript call a frame (patch 321)
- TODO: #3490 System info: the game install's own id
- TODO: #3467 Graphics options: hints on every row, rows that do nothing out, Lighting and Shaders merged (patch 344)
- TODO: #3459 Patch 327: streamed textures one mip ahead (no blur-then-sharpen while walking)
- TODO: #3491 Alt: Resistance on isolation with Courier in the kit
- TODO: #3475 Missing textures: no texture the live data asks for is missing
- TODO: #3478 Lobby bonus order: rows for stopping power, wall penetration, stamina loss from hits
- TODO: #3477 Item cards: each bonus line says what it does on hover
- TODO: #3481 M4A1: hip-fire spread x0.5 (was x0.75)
- TODO: #3461 Overdose: nothing reduces its hit; its own look in the picture and a heartbeat
- TODO: #3495 Arena: its limit 0x380000 (main had 4,388 bytes left)
- TODO: #3474 Toxic Smoke's tick parses a kit's skills only when it may have Toxic Smoke
- TODO: #3494 TAA accumulates: steady while walking and turning (temporal-aa@5, exe patch 347; capture bursts)
- TODO: #3493 Texture filtering: 16x by default, 8x to choose (patch 348); the TAA hint for #3494's resolve
- TODO: #3496 Wiki: no shown/total counter on the weapons and equipment pages
- TODO: #3487 Weapon cards: weapon-stats.tsv writes every line (M4A1 hip-fire spread)
- TODO: #3492 Self-test: the Rust code's stores may go to its own sources' data and state
- TODO: #3497 Notes: other players' bodies jump at rollback corrections, the animation is per frame
- TODO: #3498 SOCOM 16: damage 0.47, penetration 0.8
- TODO: #3500 Site kits: item cards close like the site's others; armour cards show their stat lines
- TODO: #3501 Player weapons: under 50 kills sort after the others by a rate
- TODO: #3499 Patch 326: a sun cascade's cached casters found by a table, not a walk of the frame before's list
- TODO: #3503 History: retired copies made their plain items once
- TODO: #3502 simulation_changes.tsv: the next row says each change once
- TODO: #3480 Patch 286: the match summary arrives from matches played to their end, and says what limits a full match
- TODO: #3505 SOCOM 16: its own 7.62x51 M59 round in packs of 20
- TODO: #3506 Patch 266: no hit pose at a whole step's start
- TODO: #3511 temporal-aa@6: the hands, the gun and characters are not drawn twice; less smear in motion
- TODO: #3512 Hints: no text field property Scaleform does not have (the thicknessSet warnings)
- TODO: #3513 Missing textures: no material switch turned off (the crash on Tarakanovsky Fort in rain)
- TODO: #3504 mapdata: built-keys.tsv re-recorded (#3425's dev profile sections move the digests; no built file changes)

## 8 Dec, 01:57 — TODO: the owner's words (update required)

<!-- Revision 90 (026g-rev90), released 2026-12-08 01:57 UTC. To be worded for players; what it shipped: -->

- TODO: #3433 Skills window: builds row under the title, branch tabs above the tree
- TODO: #3431 Armour sets: each set's own mask, a covered slot as its piece, the best copy on Equip whole set
- TODO: #3432 Possible modifiers: rows by type, a gap between groups
- TODO: #3434 M4A1: hip-fire spread 25 % lower
- TODO: #3429 Lobby idle: a cross-fade gives the new weapon no hands (PKP, pistols)
- TODO: #3436 Make camouflages and decals one 30% drop group
- TODO: #3437 Speedruns: columns that stay put across every switch
- TODO: #3438 Site: link to the source on GitHub on the home page
- TODO: #3440 Premium armour retired: each look the plain piece's own camouflage
- TODO: #3439 FFA: Pistols deals armour of levels 1-5, as Arms Race draws its kit
- TODO: #3441 Armour looks @2 and the M4A1's spread type: the content build passes
- TODO: #3443 Players page: favourite weapon in place of the rating; the rating removed
- TODO: #3444 Wiki: each map once, its versions inside it
- TODO: #3425 Site: pages and files gzipped, weapons' pictures as files, equipment cards laid out near the view
- TODO: #3448 Speedruns: how long each record's holder holds it
- TODO: #3447 MP7 with the MP7A1's factory silencer; MP7A1, Legend and Dusk as paints; Vychlop's built-in gone
- TODO: #3442 FFA-only room: a vote of eight, every free-for-all version once in the wiki's order
- TODO: #3445 Damage calculator: a shot sequence
- TODO: #3446 Weapon paints' glow: six paints draw 0.69d0's emission (weapon-modules@32, weapon-decal-uv@16)

## 7 Dec, 19:56 — TODO: the owner's words (update required)

<!-- Revision 89 (026g-rev89), released 2026-12-07 19:56 UTC. To be worded for players; what it shipped: -->

- TODO: #3386 /admin: one-line short cells, one account lookup, chat mutes list; Account, Bots, New account off /admin
- TODO: #3387 Admin pages: mark addresses of known VPN and hosting networks
- TODO: #3388 Admin pages: the country beside every address
- TODO: #3392 Equip whole set: a set's back piece by its tier when its name says no set
- TODO: #3394 Site kits: rank colour on the name only, cards that fit, module icons, built-in and rolled apart
- TODO: #3391 Release: fetch the country table in the preflight, keep the image build offline
- TODO: #3390 Names: no premium mark on items, here or on the site
- TODO: #3389 Lamps: London (v0.42)'s evening dims a broken tube's room probe
- TODO: #3393 Patch 282: a carried idle gives the new weapon's hands the old player's targets
- TODO: #3397 Armour sets as data: one table of every set, one reader (replaces #3375)
- TODO: #3396 Notes: the plain exoskeleton's failed default camouflage cooks are harmless
- TODO: #3372 Patch 300: a cook is hurried to its end, not for 3 s; the timing says a player's cooks after its skin
- TODO: #3395 Patch 300: a click's player never waits for one made ahead; the players kept are the weapons nearest the pointer
- TODO: #3398 Patch 282: a player made ahead keeps the idle through its first tick's selection
- TODO: #3399 Speedruns: switching the mode keeps the map; selects on one row again
- TODO: #3376 Lobby: an armour set on its pieces' cards and under the kit's weight row
- TODO: #3377 Armour sets on the site: a line a set on a player's Equipment tab, a Sets table in the wiki
- TODO: #3383 mapdata: three exact cuts in the grid builder (flight prefixes kept, step 3 with bounds, a clip's root kept)
- TODO: #3402 Lobby: computed numbers without float tails (speed tooltip's -8.2%)
- TODO: #3405 Speedruns page: title says the runs are bot matches
- TODO: #3407 Artifact Hunt: the carrier's glow on his body, not at his feet
- TODO: #3401 Pay bonuses roll: silver on guns, experience and faction reputation on body armour and trousers
- TODO: #3403 Pilgrim container: artefact power restored 0.08 %/s
- TODO: #3410 SOCOM 16 magazine 20; Vepr-12 dispersion 0.8 as the Molot
- TODO: #3404 Own camouflages: the weapon in its paint as their lobby icon; Appearance lists only what fits
- TODO: #3400 Lobby: an inventory row's card built once the pointer rests on it
- TODO: #3408 Catch the Artifact: the carrier's glow on his body, not at his feet
- TODO: #3411 Ash-12: 12.7x55 at 410 m/s, 30 rounds a pack
- TODO: #3409 Armour set bonus: a mark left of the helmet, its bonus on hover
- TODO: #3415 Heavy armour set: +1 item depth; one kit layout for every caller
- TODO: #3413 Embroidered Flag of Ireland named apart; German received experience
- TODO: #3412 Rename armour and loadouts: same window, rules and patch as the weapons'
- TODO: #3419 Bots' accuracy per match: the game's bullets and hits at humans and at bots (logging only)
- TODO: #3421 Bots' accuracy follow-ups: presses in a VecDeque, the check leaves out places that changed hands
- TODO: #3416 Speedruns: records on top, their holders linked with their clans
- TODO: #3414 Armour sets: srp's own modifiers as set bonuses (Heavy armour, Nomad)
- TODO: #3406 Lamps: a broken tube's room gives way to a lamp-free stand-in (no tint, no band)
- TODO: #3418 weapon-kit check: the Sets tables and the camo_paint icons its harness lacked
- TODO: #3380 Release 90 (no new content): one resources.db, made by the updater of a player's own files
- TODO: #3423 Pilgrim set: +1 artifact container
- TODO: #3422 Keeper of the Artifacts: London's client_objects counts after its lamps
- TODO: #3426 Server image: copy the set bonus mark the web server includes

## 7 Dec, 08:28 — TODO: the owner's words (update required)

<!-- Revision 88 (026g-rev88), released 2026-12-07 08:28 UTC. To be worded for players; what it shipped: -->

- TODO: #3309 Chemical Plant v0.21: the anomaly's liquid keeps its colour at a distance in rain
- TODO: #3319 Bot maps: a relabel or a build refuses a built dir or staging path that is not a folder
- TODO: #3301 mapdata: grid builder profile (SRP_GRID_PROFILE) and four exact flight cuts (-15 % build time, identical grids)
- TODO: #3325 Item menu: Equip instead of Apply
- TODO: #3324 Equip whole set: sets as the shown names say them; the set's back piece by name
- TODO: #3343 mapdata: kept rests replay their queries' box on a hit (memo marks)
- TODO: #3321 mapdata: memo sites' item windows made in parallel (memo floor -45 %)
- TODO: #3345 srp-grid-query seed-cache: a release's built grids put in a bench grid cache
- TODO: #3341 Patch 156: collision fill fills round shapes (artefact places, players' hit shapes)
- TODO: #3314 A match made for one place plays at once: no 20 s wait alone (patch 310)
- TODO: #3335 Gloves: chambering speed, a rolled kind (+8/+9/+10 %)
- TODO: #3351 survarium: clippy -D warnings clean (write_srp_block's arguments, two clones in a damage test)
- TODO: #3357 memo floor: walk.link a cell wider, rim re-anchoring through the press sites, walk.bridge memo site
- TODO: #3363 srp-build-maps: several maps at a time on one job-thread budget (SRP_BUILD_MAPS_JOBS)
- TODO: #3382 Release 88: release/rev88 into main
- TODO: #3384 Server image: carry the English texts the web server includes

## 6 Dec, 06:03 — TODO: the owner's words (update required)

<!-- Revision 87 (026g-rev87), released 2026-12-06 06:03 UTC. To be worded for players; what it shipped: -->

- TODO: #3296 Bots: live bug-hunt fix waves 1 and 2
- TODO: #3299 Patch 271: while the cursor is pinned no click reaches another window; the log tells a mouse that stops
- TODO: #3253 bots tallies: the SMG yardstick follows #3180's 40 m floor
- TODO: #3254 bots stand-in traps test: the enemy that walks onto the trap is alive
- TODO: #3241 Bot maps: release rebuilds through the grids' job memo (srp-build-maps SRP_GRID_MEMO)
- TODO: #3255 Desync capture: a split's sides wait for the reports that decide them
- TODO: #3300 PvB: keep a match 30 s for its last player who timed out, so it can come back (SRP_PVB_REJOIN_S)
- TODO: #3294 Bot maps: a shared cache of built files on the 0.26g host over ssh (srp-build-maps, srp-map-cache)
- TODO: #3303 map-cache: gc stops on an unreadable claim; memo-built grids stay local unless asked; gc evicts old sight names
- TODO: #3267 Grid memo: sites for the narrow jumps, risers and windows; keys by site body fields and job windows
- TODO: #3306 Patch 271: capital letters again: the polling thread reads its queue at every poll (the block read removed)
- TODO: #3260 Bot maps: fixed fastest bot, grid-only reuse in release builds, narrower SRC_GRID and grid key inputs
- TODO: #3307 0.21 maps: the fill lights of Artifact Hunt and rain/evening Free for All drawn by 0.21's rule
- TODO: #3289 Patch 300: a kept lobby player stays on the profile it was made from (rev85 lobby crash)
- TODO: #3305 Lobby: Equip whole set in an armour piece's right-click menu
- TODO: #3308 Patch 156: collision players and collision artefacts
- TODO: #3310 Body armour rolls +1 ammo bag
- TODO: #3313 Lobby: the Freedom suit's energy costs in gold (the most a property that does not roll gets)
- TODO: #3312 Patch 309: a weapon hidden while aimed leaves nothing in the scene (the floating weapon after a match)
- TODO: #3295 Bot maps: file keys without code fingerprints, a guard check, and relabel instead of rebuild
- TODO: #3317 release: the bots' built maps under main's file names (the relabel of #3295)
- TODO: #3315 The rolled ammo bag stacks with built-in ammo bags
- TODO: #3318 Bot maps: relabel only grids and sight trees, and only when the old SRC_GRID is this binary's

## 5 Dec, 18:11 — TODO: the owner's words (update required)

<!-- Revision 86 (026g-rev86), released 2026-12-05 18:11 UTC. To be worded for players; what it shipped: -->

- TODO: #3293 No gun kick: every weapon's kick times 0

## 5 Dec, 13:44 — TODO: the owner's words (update required)

<!-- Revision 85 (026g-rev85), released 2026-12-05 13:44 UTC. To be worded for players; what it shipped: -->

- TODO: #3223 Bot maps: the fastest bot level in 1 % steps; release.sh --no-bot-data names the maps Player vs Bots loses
- TODO: #3225 Lobby: no guessed item id ever sent to the server (stash map bought from the results screen)
- TODO: #3222 Artifact Hunt: no 1.9 KB copy of the hunt per apply_modifier (sim thread -0.5 %)
- TODO: #3220 Patch 137: the streaming records' memory asked for a few records ahead of their update
- TODO: #3212 Declare the oxygen quick slot hook's second way out
- TODO: #3213 Sprint to shot: what the delay is (the sprint clip's fade-out, at most 300 ms)
- TODO: #3221 Patch 291: with TAA the copy_rewrite pass draws straight into the TAA's input (one full-screen copy a frame fewer)
- TODO: #3215 release.sh: the slow independent parts at the same time
- TODO: #3227 tuning/mod.rs: the grid step's re-exports one item a line (fixes sorted_use after #3223)
- TODO: #3211 Performance readout: what limits the frame rate, on the match hud (patch 285)
- TODO: #3232 Stats boards: a map taken out of the game data is on no board by map
- TODO: #3230 Arms Race: a rollback takes back the copy its pick had
- TODO: #3235 Lobby: a whole inventory again rebuilds only what changed (the freeze at Change and at upgrades)
- TODO: #3226 Lobby card: a place for the Freedom exoskeleton's energy line
- TODO: #3239 Pickup: a rollback's animation tree bound to the gun in hands
- TODO: #3242 Patch 294: the lobby movie given what an inventory answer changed, and its calls timed (SKHID_LOBBY_TIMING)
- TODO: #3252 Arms Race: level 3-5 kit, medkit first, three-part ladder, drawn ammunition; 4x scopes rarer and overloaded kits relieved (Roulette too)
- TODO: #3263 temporal-aa@4: the same 2xTAA picture at less cost
- TODO: #3268 Exe patches: the arena's limit 0x320000 -> 0x340000 for patches 286 to 307
- TODO: #3236 Patch 293: newer instructions where the processor has them, chosen once at the start (frustum test in AVX2 first)
- TODO: #3237 Patch 134 in AVX2: shader constants compared and copied 32 bytes a step
- TODO: #3219 Patch 271: the raw mouse a block of GetRawInputBuffer's a frame, no empty peek (a poll's cost no longer grows with the mouse's polling rate)
- TODO: #3243 Side state: the audit of what patches keep outside the world, its homes, and forced rollbacks in a replay
- TODO: #3269 Hook tests: a cpu stub for simd_variants() (the self-test since #3236)
- TODO: #3251 Patch 307: grass culling walks the grass tree only as far as its caller keeps patches (exact, ~0.17 ms/frame)
- TODO: #3270 Updater: one route a run for every request to the site
- TODO: #3246 Patch 297: the particles' turbulence update in Rust, the game's floats
- TODO: #3247 Patch 298: the particle emitter's box grown in SSE lanes, the same floats
- TODO: #3248 Patch 296: a bone's layers mixed from the animations that reach it, found once (same floats)
- TODO: #3249 Patch 299: a quaternion's six sines and cosines in one pass, two angles at a time (patch 136's floats)
- TODO: #3240 Measure performance: a launcher tick, a file a match, a summary to the server (patch 286)
- TODO: #3271 Chat: each kept line has its place; a match shows only its own, room and general keep 100
- TODO: #3273 Lobby: a worn oxygen tank keeps its icon in the back slot
- TODO: #3277 Attachments window: every attachment that fits, the unowned ones as shop tiles, bought into their slot
- TODO: #3276 New accounts: preset 1 at level 15, preset 2 at 10, preset 3 the MP7; 100k silver
- TODO: #3278 Information window: another player's pockets drawn with that kit's size and skills (patch 308)
- TODO: #3274 Lobby: an armour change shows on the character already there, its idle untouched (patch 300)
- TODO: #3281 New accounts: the grant as before, with the owner's changes on top
- TODO: #3283 Site build: a --with patch the release already lists with the same bytes is that row

## 4 Dec, 19:00 — TODO: the owner's words (update required)

<!-- Revision 84 (026g-rev84), released 2026-12-04 19:00 UTC. To be worded for players; what it shipped: -->

- TODO: #3183 Fix late joins after an Arms Race weapon promotion
- TODO: #3184 Reduce Pilgrim armor by one point and add 1 kg to the pants
- TODO: #3185 Keep Possible modifiers in place when pressing Change
- TODO: #3187 Give the Pilgrim vest one built-in ammo bag
- TODO: #3186 Apply lobby actions locally and predict item rerolls
- TODO: #3188 Restore Pilgrim armor and give the Zubr set +2 armor
- TODO: #3189 Shorten the orange Medikit heal to 2.5 seconds
- TODO: #3190 Show the oxygen quick slot only when the kit has room
- TODO: #3191 Enable back armor rolls on all vests and update equipment bonuses
- TODO: #3192 Give the Duty exoskeleton set +2 armor
- TODO: #3195 Explain Borderless and Vertical sync in Graphics settings
- TODO: #3198 Reduce medkit weights and show exact weights on item cards
- TODO: #3199 Fix the Freedom exoskeleton energy costs label
- TODO: #3205 Pilgrim pants back to 4 kg, Pilgrim vest 15 kg
- TODO: #3206 Machine guns: 15 % less recoil
- TODO: #3207 Veles helmet: aiming time -10 % (was -8 %)
- TODO: #3208 Keeper helmet: 70 armor; Keeper mask: explosion damage -15 %
- TODO: #3210 Every gun's kick 30 % smaller
- TODO: #3209 Aiming 10 % faster on every weapon; aiming-time bonuses 6/7/8 %

## 4 Dec, 13:39 — TODO: the owner's words (update required)

<!-- Revision 83 (026g-rev83), released 2026-12-04 13:39 UTC. To be worded for players; what it shipped: -->

- TODO: #3143 fix(bots): isolate thread-local FALLS_CLOSED across concurrent maps
- TODO: #3144 match-server: poll concurrent bot matches across worker threads
- TODO: #3145 lobby-server: cap PvB team size via SRP_PVB_MAX_TEAM_SIZE (default 8)
- TODO: #3146 PvB slot protection: anti-AFK, zero-activity kick, cooldown, reward floor
- TODO: #3147 Isolate PvP from bot matches via async non-blocking bot workers
- TODO: #3148 Site: FFA versions by their share, plain first
- TODO: #3141 Medkits: the orange one heals all of the pain, the yellow one half again
- TODO: #3140 Calculator: built-in regeneration in the healing section
- TODO: #3149 Pilgrim vest, container and pants buffs
- TODO: #3153 Three grades a rolled kind
- TODO: #3156 Lobby: the Regeneration box shows when healing starts and how long it takes
- TODO: #3152 Catch the Artifact: the mode notice in each account's first three matches
- TODO: #3150 Catch the Artifact: always one artefact
- TODO: #3159 Three grades: the leftovers of five (a test, wiki tests, comments, notes)
- TODO: #3160 Settings: Names on minimap
- TODO: #3161 Black Market Medkit: heals 10 % of the arms and legs
- TODO: #3155 Sell duplicates: what it sells and keeps, in a tip on hover
- TODO: #3157 Release: checks in parallel, the site and content builds from their caches, the image cache out of /var/tmp, a precheck
- TODO: #3162 Stats: a public match counts with 2 players; drop the history note
- TODO: #3158 Freeze Tag: thaw progress falls when nobody thaws, never resets
- TODO: #3154 Wiki: supplies page (medicines, boosters, grenades and traps)
- TODO: #3163 Wiki weapons: how many kits hold each weapon
- TODO: #3166 Quiet steps +12 %; bot-match drop chance defaults to 1
- TODO: #3167 Changelog: revisions 81 and 82
- TODO: #3168 Wiki browser check: the Supplies page in the index
- TODO: #3171 Kill feed: one line a death (patch 281)
- TODO: #3172 Stats: record 2-5 player matches, recount past ones once
- TODO: #3174 Reliability removed from the game
- TODO: #3173 Reroll: offer every choice there is, up to three
- TODO: #3175 Wiki: a value and its unit stay on one line
- TODO: #3170 Wiki index: five tiles a row
- TODO: #3169 Weapon balance audit: tests over the data, a check row
- TODO: #3176 Premium copies that are their plain item retired; the shop's bundles gone
- TODO: #3134 Overdose: the first dose loads nothing (notes, re-kit rows); no fix
- TODO: #3139 FFA: Arms Race (mode 20)
- TODO: #1615 Starting release.sh authorizes the release
- TODO: #3177 Give four backpacks distinct supply and recovery bonuses
- TODO: #3178 Restore the Black Market Medkit’s original limb healing
- TODO: #3179 Simplify My room and show wider map previews when voting
- TODO: #3180 bots: fix skill-1.0 aim error inversion, SMG range floor, and 40+m burst tails
- TODO: #3181 Fix Arms Race promotion, loadouts and widescreen timer

## 3 Dec, 08:29 — Game update 82 (update required)

<!-- Revision 82 (026g-rev82), released 2026-12-03 08:29 UTC. -->

### English

* **FFA: Catch the battery** is now **FFA: Catch the artifact**.
-# Holding the battery felt too restrictive. The artifact from Artifact Hunt is way less so.
* Backpacks no longer roll regeneration; a rolled regeneration on your backpacks became **Ammo crate refill time**. New modifiers rollable on backpacks: back armor, ammo crate refill time, backpedal speed, explosion damage.
* **Rations** start regeneration 1 s sooner (was 2 s) and no longer heal to full.
* Slight regeneration bonuses nerf.
* Yellow medkit heals 100% of pain.
* Green medkit gives the painkiller effect for 10 s after its heal.
* Fixed the wobble with 2xTAA.

### Українська

* **FFA: Злови батарею** тепер **FFA: Злови артефакт**.
-# Тримати батарею було надто обмежливо. З артефактом із Полювання на артефакти значно вільніше.
* Рюкзаки більше не отримують регенерацію; регенерація на ваших рюкзаках стала **Часом поповнення з ящика боєприпасів**. Нові модифікатори, які можуть випасти на рюкзаках: броня спини, час поповнення з ящика боєприпасів, швидкість руху назад, шкода від вибухів.
* **Сухпайок** запускає регенерацію на 1 с раніше (було 2 с) і більше не лікує повністю.
* Трохи послаблено бонуси регенерації.
* Жовта аптечка знімає 100% болю.
* Зелена аптечка дає ефект знеболювального на 10 с після лікування.
* Виправлено тремтіння картинки з 2xTAA.

### Русский

* **FFA: Поймай батарею** теперь **FFA: Поймай артефакт**.
-# Держать батарею было слишком ограничивающе. С артефактом из Охоты за артефактами гораздо свободнее.
* Рюкзаки больше не получают регенерацию; регенерация на ваших рюкзаках стала **Временем пополнения из ящика боеприпасов**. Новые модификаторы, которые могут выпасть на рюкзаках: броня спины, время пополнения из ящика боеприпасов, скорость движения назад, урон от взрывов.
* **Сухпаёк** запускает регенерацию на 1 с раньше (было 2 с) и больше не лечит полностью.
* Немного ослаблены бонусы регенерации.
* Жёлтая аптечка снимает 100% боли.
* Зелёная аптечка даёт эффект обезболивающего на 10 с после лечения.
* Исправлено дрожание картинки с 2xTAA.

## 3 Dec, 00:10 — Game update 81 (update required)

<!-- Revision 81 (026g-rev81), released 2026-12-03 00:10 UTC. -->

### English

* Added new **FFA: Catch the battery** mode. Wins the player who holds the battery in hands the longest.
* **Full Recovery** skill to replace **Supply Pocket** in medical tree.
* Fixed multiple resync issues.
* Fixed multiple freezes.
* UI/UX improvements to show rollable modifiers.
* The keeper helmet can close its visor.
* Tried again to fix the ghosting with 2xTAA.
* Hitmarkers are not seen through the walls (third attempt)
* Walls are a bit more easy to penetrate.
* Faster health regeneration:
  * it starts 5.5 s after a hit (was 8 s);
  * the body heals to 50 % in 8 s (was 16.7 s); pain fully in 10 s;
  * regeneration modifiers on equipment are +12.5–37.5 % (were +5–15 %);
  * **Metabolism**: 3 points of −0.5 s each (was 4 of −1 s);
  * a full regeneration build (Metabolism, **Rations**, three +37.5 % items, **Full Recovery**) starts healing 2 s after a hit, heals the body fully in 6.4 s and pain in 4 s.

### Українська

* Додано новий режим **FFA: Злови батарею**. Перемагає гравець, який найдовше тримає батарею в руках.
* Навичка **Повне відновлення** замінює **Кишеню для припасів** у медичному дереві.
* Виправлено низку проблем із ресинхронізацією.
* Виправлено низку фризів.
* Покращено інтерфейс: тепер видно, які модифікатори можуть випасти.
* Шолом **"Хранитель"** тепер може опускати забрало.
* Ще одна спроба виправити шлейфи з 2xTAA.
* Хітмаркери більше не видно крізь стіни (третя спроба).
* Стіни трохи легше пробивати.
* Швидша регенерація здоров'я:
  * вона починається через 5,5 с після влучання (було 8 с);
  * тіло відновлюється до 50 % за 8 с (було 16,7 с); біль повністю за 10 с;
  * модифікатори регенерації на спорядженні +12,5–37,5 % (було +5–15 %);
  * **Метаболізм**: 3 очки по −0,5 с (було 4 по −1 с);
  * повна збірка на регенерацію (Метаболізм, **Сухпайок**, три предмети по +37,5 %, **Повне відновлення**) починає лікування через 2 с після влучання, відновлює тіло повністю за 6,4 с, а біль за 4 с.

### Русский

* Добавлен новый режим **FFA: Поймай батарею**. Побеждает игрок, который дольше всех держит батарею в руках.
* Навык **Полное восстановление** заменяет **Карман для припасов** в медицинском дереве.
* Исправлен ряд проблем с ресинхронизацией.
* Исправлен ряд фризов.
* Улучшен интерфейс: теперь видно, какие модификаторы могут выпасть.
* Шлем **"Хранитель"** теперь может опускать забрало.
* Ещё одна попытка исправить шлейфы с 2xTAA.
* Хитмаркеры больше не видны сквозь стены (третья попытка).
* Стены стало немного легче пробивать.
* Более быстрая регенерация здоровья:
  * она начинается через 5,5 с после попадания (было 8 с);
  * тело восстанавливается до 50 % за 8 с (было 16,7 с); боль полностью за 10 с;
  * модификаторы регенерации на снаряжении +12,5–37,5 % (было +5–15 %);
  * **Метаболизм**: 3 очка по −0,5 с (было 4 по −1 с);
  * полная сборка на регенерацию (Метаболизм, **Сухпаёк**, три предмета по +37,5 %, **Полное восстановление**) начинает лечение через 2 с после попадания, восстанавливает тело полностью за 6,4 с, а боль за 4 с.

## 2 Dec, 09:44 — Game update 80 (update required)

<!-- Revision 80 (026g-rev80), released 2026-12-02 09:44 UTC. -->

### English

* Recoil doesn't stop climbing after ~8th shot.
* Fixed multiple animation issues from the previous release.
* Improved camo on weapons.
* Fixed multiple bugs causing mouse capture issues.
* Added new **Borderless** option in settings. This fixes multiple Alt+Tab issues.
* Added permanent **FFA-only** room.

### Українська

* Віддача більше не перестає зростати після ~8-го пострілу.
* Виправлено кілька проблем з анімаціями з попереднього релізу.
* Покращено камуфляж на зброї.
* Виправлено кілька помилок, що спричиняли проблеми із захопленням миші.
* Додано нову опцію **Без рамки** в налаштуваннях. Вона виправляє кілька проблем з Alt+Tab.
* Додано постійну кімнату **FFA-only**.

### Русский

* Отдача больше не перестаёт расти после ~8-го выстрела.
* Исправлено несколько проблем с анимациями из предыдущего релиза.
* Улучшен камуфляж на оружии.
* Исправлено несколько ошибок, вызывавших проблемы с захватом мыши.
* Добавлена новая опция **Без рамки** в настройках. Она исправляет несколько проблем с Alt+Tab.
* Добавлена постоянная комната **FFA-only**.

## 1 Dec, 11:24 — TODO: the owner's words (update required)

<!-- Revision 79 (026g-rev79), released 2026-12-01 11:24 UTC. To be worded for players; what it shipped: -->

- TODO: #3012 srp-069d 0.2.1: lobby fixes and world host memory and CPU
- TODO: #3014 Restore factory silencers and port 0.69 weapon firing sounds
- TODO: #3013 Reduce repeated work in the HUD, streaming, visibility, footsteps and shader constants
- TODO: #3015 Smooth third-person turns and sample animated hit shapes at bullet crossing
- TODO: #3017 Check the last WoW64 memory block before sizing startup arenas
- TODO: #3018 Avoid the initial heap allocation in compound convex sweeps and record allocation profiles
- TODO: #3019 Port retail room acoustics and keep movement audio independent of visual contacts
- TODO: #3024 Plant the feet and smooth the knees during standing turns

## 30 Nov, 14:18 — TODO: the owner's words (update required)

<!-- Revision 78 (026g-rev78), released 2026-11-30 14:18 UTC. To be worded for players; what it shipped: -->

- TODO: #3005 Retain Scaleform thread commands while queued for rendering

## 30 Nov, 13:14 — TODO: the owner's words (update required)

<!-- Revision 77 (026g-rev77), released 2026-11-30 13:14 UTC. To be worded for players; what it shipped: -->

- TODO: #2958 Patch 228: movement while aiming held off (rev76 desyncs)
- TODO: #2959 Hotfix: the new armour kinds' best rolls in gold; the hud's artefact power change drawn whole
- TODO: #2961 Give the Zarya 4N oxygen cylinder one ammo bag
- TODO: #2962 Add Belarusian, Polissian and Kashubian embroidery camouflages
- TODO: #2965 Add Horo and ENA cloth decals for 10 million silver each
- TODO: #2978 Restore aimed movement bonuses and synchronize shared Spring movement
- TODO: #2983 Give the MP7, P90 and Vector distinct roles against heavy armour
- TODO: #2988 Extend the 9A-91 full-damage range to 25 m
- TODO: #2987 Show Artefact Master bonuses and align movement rolls with their card values
- TODO: #2989 Show WALLS % on the player leaderboard and weapon stats
- TODO: #2980 Reduce per-frame animation, collision and UI work and speed bot decisions
- TODO: #2994 Reduce bullet simulation and collision costs during automatic fire
- TODO: #2998 Add Ahegao Brushstrokes camouflage
- TODO: #2999 Add grenade throw-time rolls to gloves
- TODO: #3001 Build the Maps page from revision 77 and earlier HUDs

## 29 Nov, 20:15 — TODO: the owner's words (update required)

<!-- Revision 76 (026g-rev76), released 2026-11-29 20:15 UTC. To be worded for players; what it shipped: -->

- TODO: #2781 wiki: Modes tile's Protective device icon, Maps' battery back, Vostok (v0.69)'s render
- TODO: #2785 wiki: camouflages and decals
- TODO: #2791 wiki camouflages and decals: the shelves alone
- TODO: #2795 Collision view: the whole command only in a private room's match or a replay (patch 156)
- TODO: #2173 Crash reporter: players' dumps list the address space's regions and the threads' starts
- TODO: #2807 Weapon view: its pictures decoded only while the window shows them
- TODO: #2808 srp-069d 0.2.0: world host memory, map limit and room, bots_per_team, camouflage in the lobby
- TODO: #2813 srp-069d setup: small machines also get the fit with max_matches = 2
- TODO: #2815 Attachments: resolve a weapon config once while it is among the recent ones
- TODO: #2810 Patch 222: the sun's shadows drawn again whole after a camera cut (School's terrain_06 sunlit after a jump)
- TODO: #2809 Patch 221: a material's own shaders, constants and textures (0.69d's water program for Cologne (v0.69))
- TODO: #2415 School (v0.69): maps 257, 256, 299 and 116 (pack school-069d@2), level 27
- TODO: #2817 Updater: the launcher's time left is of every patch still to come
- TODO: #2793 Cologne (v0.69): maps 543-546 (pack cologne-069d@3, lighting @20), level 30
- TODO: #2820 Patch 85: a loaded record's gun gets no user of ours
- TODO: #2840 Per-PC stats for performance: which hardware and Windows builds our players run
- TODO: #2838 Patch 223: the god rays worked out once a frame
- TODO: #2843 Patch 224: the sky's forward stage copies the scene only for its models
- TODO: #2846 Portuguese: four lobby texts that did not fit
- TODO: #2841 Stats: a player's matches sort by their headings, both ways
- TODO: #2832 World round trip: name patch 117's read-entry site with its check
- TODO: #2833 Head clearance check: stub CreateFileA for the patches' log
- TODO: #2834 Breath hit check: leave patch 180's sway-store site out of the original-bytes range
- TODO: #2835 Sight view check: the scope view comes back by the switch's effective aim (#2707)
- TODO: #2844 Modification rolls test: expect the card values modifications.tsv's edit makes
- TODO: #2848 Vostok layout check: Research's own entries where the edit list put them (#2751)
- TODO: #2849 v021d-weather: leave the day-and-weather overlays out of the day source
- TODO: #2850 PvB end-to-end test: no free-for-all rows in the status
- TODO: #2842 Bots' kits: the best players' different kits and a few lower ones, weapons apart
- TODO: #2836 Rooms with bots: the maker picks the team size (6, 8 or 10 a side)
- TODO: #2854 Wiki equipment: how often each piece is worn
- TODO: #2856 Wiki equipment: what a piece comes with, in its row
- TODO: #2827 Voice chat: wall rays only to the players heard talking
- TODO: #2857 Pilgrim set: pocket capacity on container and pants, ammo bags on the vest
- TODO: #2828 Use prompt: the offer sent to the HUD only when it changes
- TODO: #2858 Force Protein: weight limit +5 kg
- TODO: #2859 Login server: an unknown request's line names the address it came from
- TODO: #2862 Corpse shot: "колбаску" in 3% of the death sounds (death-sound-021d@7)
- TODO: #2861 Movement speed +6 % for everyone; gear's movement rolls +0.6..+3 %
- TODO: #2831 Lobby icons: cut from the movie's sheets when first shown
- TODO: #2865 Squads: late joiners play in a squad; a game started anew keeps its squad
- TODO: #2863 Artifact-master: its holder's artefacts keep 90% per activation, not 80%; cooldown bonus off
- TODO: #2868 Movement and protein follow-ups: release types, dictionary keys, card rounding
- TODO: #2855 Rooms and bot matches: one kind each; a room with bots' results screen takes a drop card
- TODO: #2867 Armour: rolled slow from bullets (vests), movement while aiming (boots), crouch-walk speed (trousers); patch 228
- TODO: #2874 Patch 237: a draw's matrices without stalls (transpose and set_w, the same bytes)
- TODO: #2881 Admin-made accounts; sign-in user names as a type, connection limits
- TODO: #2879 Patch 230: a sun cascade that did not move keeps its cache
- TODO: #2825 Patch 225: btDbvt's ray walk with its stack on the stack (exact, sim thread -9 %)
- TODO: #2826 Patch 226: the IK solver's locator names without vsnprintf (exact, sim thread -1 %)
- TODO: #2870 Patch 136: the knot search four knots a try (exact, sim thread -1.5 %)
- TODO: #2871 Patch 234: the model tree's frusta from flat arrays, four objects a test (same objects, main thread -3.5 %)
- TODO: #2869 Squads: one state machine; a game gone from its match keeps its squad; a lone late joiner gets a squad id (T205, T206)
- TODO: #2882 Checks: v021d-weather is run by hand, not on every change
- TODO: #2873 Patch 229: srp's own player modifiers beside the game's 68 (37 free, 29 the game's)
- TODO: #2888 World load: weapon ammo ids, magazine, fire-queue type and lamp history as the game holds them
- TODO: #2889 re-kit: res_texture::create_shader_resource_view (0x3D0B80)
- TODO: #2887 Patch 252: a tick that starts the oxygen tank at every respawn
- TODO: #2821 Patch 220: the frustum test of a box, four planes at a time, the same verdicts
- TODO: #2822 Patch 235: aabb::modify without a branch per term, the same floats
- TODO: #2824 Patch 233: the material effects cook frees the second array query_effects made for it
- TODO: #2830 Patch 253: a Flash image's staging copy is let go once it is in its texture
- TODO: #2884 Six quick places in all, the oxygen tank's among them
- TODO: #2898 Training Camp: Team Deathmatch and Freeze Tag held out for now
- TODO: #2903 Perk slots harness: answer a switch as soon as its shake is over
- TODO: #2904 Fonts: every letter of our texts and names; Scaleform's missing glyph logged once
- TODO: #2896 tools/check: a check keeps only its newest failure's work folder
- TODO: #2829 Patch 137: texture streaming's bookkeeping only on the frames that read it
- TODO: #2907 Patch 137: the pending removal walks the records by their own copy of the owner
- TODO: #2926 Patch 126: a heap's usage counted from its free lists, not every chunk (the report's close spike 18-20 ms to 3.5 ms)
- TODO: #2917 Patch 182: a streamed texture with no free slot of its size gets a new one (blurred textures on Cologne)
- TODO: #2920 Patch 215: the motion blur no longer smears a scope in a strafe (the first person's motion vectors written whole)
- TODO: #2921 Patch 257: a replay's controls advanced only while they are shown
- TODO: #2916 Patch 255: the frame rate limit with DirectX 11 too
- TODO: #2927 A match with bots never moves rating; farm caps with two humans in it
- TODO: #2908 File check: the lookups and hashes on a thread of their own
- TODO: #2925 Bake completions: 1.5 ms a frame, 16 places, 256 saves pending
- TODO: #2928 SCAR-H and G3SG/1 ammo: 30-round packs
- TODO: #2894 Bots' body: the game's step (0.8 m) and steepest ground (55°)
- TODO: #2877 renderer-026g: the SSAO programs, and why their stripes are the engine's at any strength
- TODO: #2929 Masks: face armour closer to the full helmets'
- TODO: #2932 Level 11-14 armour sets: more armour, one identity each from the new built-in kinds
- TODO: #2930 More Onyx and Spring: 5 each on the Schools and Chemical Plant and Fort v0.21
- TODO: #2886 Lobby and match: any quick place on any quick key
- TODO: #2934 Player vs Bots: drops and rewards up to level 11, pay share 0.35
- TODO: #2935 Trousers: backpedal speed, a rolled kind of every pair
- TODO: #2936 Body armour: rolled blast protection, explosion damage -5..-15 %
- TODO: #2937 Boots: quiet steps, a rolled kind of every pair
- TODO: #2939 Level 11-14 sets: the new bonuses built in
- TODO: #2941 Exe patch 260: the engine arena 512 KiB, so a 63rd patch file does not end the game
- TODO: #2940 Weapon view: one preview draw a frame, each picture decoded once while open
- TODO: #2885 0.69d maps, one pipeline: rudnya-069d@14, vostok-069d@10, school-069d@13, cologne-069d@7, lighting@28, with exe patches 203 (#2914) and 240 (#2906)
- TODO: #2902 School (v0.69) and Cologne (v0.69): Blackout, Free for All and their site renders
- TODO: #2911 Vostok (v0.69): Blackout and Free for All; Cologne (v0.69): Freeze Tag and Artifact Hunt
- TODO: #2895 Cologne (v0.69) notes: the dark rooms and the white grass (stacked on #2853)
- TODO: #2905 Tap and hold key bindings: a key's hold is a second action (exe patch 258)
- TODO: #2938 Bindings: a key on two rows is greyed on both
- TODO: #2943 srp-validate: a world's fields as a game writes them together
- TODO: #2942 Lobby: the maps' loading pictures decoded only while the loading screen shows one (-105 MB of the Flash arena)
- TODO: #2948 srp-validate: an object may still name a player who left mid-use
- TODO: #2535 Patch 261: mt_draw does not tick a player with no animation tree
- TODO: #2946 checks.tsv: one tank-place row
- TODO: #2944 Weapons fall to 70 % of their damage, not 60 %; VHS-2 full damage to 22 m
- TODO: #2947 Camouflage atlas: six drawn and printed motifs (camo-atlas@6, 307 items)
- TODO: #2950 content_edit: an armour bonus cell makes a built-in list the piece lacks (build-content stops at armor.tsv)
- TODO: #2945 checks.tsv: one tank-place row (tools/check refused the manifest)
- TODO: #2951 Quick keys (#2886) follow-ups: srp-validate's clippy, the lobby and presets tests
- TODO: #2952 hold_keys: clippy (patches-crate)
- TODO: #2953 Stale tests: lamp-authoring's paths, wiki-browser's power steps
- TODO: #2954 release-scripts: build-content's stand-in names its own compacted configs
- TODO: #2949 Patch 167: a hit a re-simulation makes again keeps its mark

## 27 Nov, 23:34 — TODO: the owner's words (update required)

<!-- Revision 75 (026g-rev75), released 2026-11-27 23:34 UTC. To be worded for players; what it shipped: -->

- TODO: #2715 Release: a stopped run keeps the patch it uploaded; self-test's Onyx hint check without 75 %
- TODO: #2718 Patch 215: first-person optics and parts move with the view in TAA (no see-through optic)
- TODO: #2723 Larkspur II: a worn Larkspur's energy is its share of the whole bar
- TODO: #2728 Patch 47: the decal editor starts only on a decal its item holds, and its preview reads only an entry there is
- TODO: #2724 Artifact Hunt: a carrier who leaves drops the artefact where he stood (no free delivery on rejoin)
- TODO: #2729 Patch 205: an empty reload stays empty after the seat (the two-clip reloads keep their first pick)
- TODO: #2730 Patch 216: a Scaleform filter whose temporary target was not made is drawn without it; a death's breadcrumb once a life
- TODO: #2597 Patch 203: the church's light line and seams, 0.69d's local probe tier (rudnya-069d@9, three-maps-021-lighting@16)
- TODO: #2698 Rudnya (v0.69) @10: the ground types meet as in 0.69d, no straight seams (terrain overlays cut by their masked weight)
- TODO: #2731 stk2-camo@2: the Novice's back print and collar, the loner's whole shirt and scarf
- TODO: #2732 Patch 217: the exoskeletons' legs take the body's camouflage (exo-camo@2)
- TODO: #2267 Relay: log what it carried; sign-in lines name the route
- TODO: #2734 Kit names per loadout: a kit renamed in one keeps its name in the others
- TODO: #2735 Skills window: a right click takes a point back, confirmed or not
- TODO: #2737 Add match input summaries to client reports
- TODO: #2739 Match history: the matches of before it, made again from their recordings, ordered by their end
- TODO: #2740 Strong Bones: its text says it does not raise the pain threshold
- TODO: #2741 Damage calculator: the client/build stamp removed
- TODO: #2742 Wiki artefacts: the power each activation leaves, and each kind's numbers by activation
- TODO: #2745 Match server: log resource integrity checks
- TODO: #2750 Patch 117: a particle presenter does not read back an entry of no effect
- TODO: #2736 Patch 218: the player's weapon view (the held gun's FOV, sight distance toward revision 73)
- TODO: #2751 World reacts: more map things break, fly off or ring
- TODO: #2753 wiki: sharp pictures for the index's Maps and Quests tiles
- TODO: #2754 HUD short messages stay their time: Freeze Tag's reveal popups and Free for All's end message
- TODO: #2755 Artifact Hunt: the clock and the wave show the same second; waves every 20 s
- TODO: #2756 Rooms: a card on Military Warehouses drawn again (its map in the pool sent)
- TODO: #2758 Free for All spawns at the owner's picks: Fire Station 9 more, London (v0.32) 26 more
- TODO: #2743 Rudnya (v0.69): rudnya-069d@11, decals at 0.69d's own size
- TODO: #2757 Rudnya (v0.69) Free for All at native Rudnya's spawns
- TODO: #2761 Military Warehouses: a private room plays its Free for All plain again
- TODO: #2763 Freeze Tag's notices at the battery message's place and size (reveal popups, round and match results)
- TODO: #2764 London (v0.42) in Free for All at the owner's 20 picks
- TODO: #2766 Upgrade window: a weapon's camouflage slot lists the camouflages, filled too
- TODO: #2762 Patch 132: the game's own orbit once the player has the controls; only the spawn kept out of the body
- TODO: #2767 Shop: Sell in a kit item's right-click menu, as in the inventory
- TODO: #2768 build-content: London (v0.42)'s type rows cover its Free for All projects
- TODO: #2420 Vostok Radar Station (v0.69): maps 258 and 259 (pack vostok-069d@6, lighting @19)
- TODO: #2765 Weapon bodies: weapon-modules@13, gloss and Fresnel by 0.69d0's own formulas
- TODO: #2771 London (v0.42) Free for All: the loose pieces' indices follow the removed ammo crates
- TODO: #2769 Station: Free for All at the owner's 60 picks too, and Racket only in open rooms
- TODO: #2759 FFA: Pistols, everyone the same two pistol kits of one level band (10 % of FFA cards); the plain FFA's wiki plaque
- TODO: #2770 Rudnya (v0.21) and Chemical Plant (v0.21) in Free for All at the owner's picks
- TODO: #2773 build-content: Rudnya (v0.21)'s and Chemical Plant (v0.21)'s type rows cover their Free for All projects
- TODO: #2716 Release: no world check; the self-test from the preflight on, URLs checked once
- TODO: #2774 build-content: the memory budget, each map's grass world and its configs in the unmanaged arena
- TODO: #2775 build-content: the dictionary and Vector Laboratory's projects compacted after the edit lists
- TODO: #2776 wiki maps: the battery is the Protective device's mode icon
- TODO: #2777 Maps tab: Vostok (v0.69) released before its top-down render, its minimap only

## 26 Nov, 20:38 — TODO: the owner's words (update required)

<!-- Revision 74 (026g-rev74), released 2026-11-26 20:38 UTC. To be worded for players; what it shipped: -->

- TODO: #2607 Calculator: VSSK's built-in bonus beside the ones it rolls
- TODO: #2613 srp-069d: Skhid (Схід) server for Survarium 0.69d
- TODO: #2614 tools/check: srp-069d rows (cargo test, check-public) and its AGENTS.md section
- TODO: #2628 Add Bottled fumo and Neco-Arc as give-only decals
- TODO: #2637 Add 299 camouflage patterns and rebalance match rewards
- TODO: #2627 Freeze Tag: clear halos on exit and freeze mid-round joiners
- TODO: #2643 Camouflage atlas: drop-only items, translated names, real drop-rate edits
- TODO: #2638 Fix weapon decals appearing on faces that share texture coordinates
- TODO: #2648 Stats: Kills/min and Experience/min in the In matches panel
- TODO: #2649 Artifact Hunt: no marker over an enemy carrier's head, the minimaps alone
- TODO: #2651 Updater and server: drop the one-time restore of resources.db
- TODO: #2653 Patch 205: a reload left after the magazine is in keeps the new magazine (reload-commit-1)
- TODO: #2658 Patch 210: the sync log (SKHID_SYNC_LOG), the owner's desync and map diagnostic
- TODO: #2645 Wiki maps: anomalies, and how each gives its artefacts
- TODO: #2650 Restore 0.69d0's sight size for every gun: eye plane and first-person projection
- TODO: #2666 Match server: the desync capture, both sides' worlds at a split with their first differing field
- TODO: #2662 Second sights: an optic on the gun's side (0.69d0's MPR45), switched with Y, simulated as retail
- TODO: #2670 Remove an approved batch of dead code (0.21d stack in srp-026g, mode intro, small items)
- TODO: #2668 Docs that no longer match the code: AGENTS.md, skills, READMEs, notes
- TODO: #2659 srp-069d: docs and comments that no longer match the code
- TODO: #2667 Comments that no longer match the code (srp-026g, client)
- TODO: #2671 Freeze Tag: the last fighter's red mark on the maps after 15 s with a countdown for everyone, and a mode notice
- TODO: #2652 Camouflage atlas: the owner's selection, 301 items (camo-atlas@5)
- TODO: #2672 Cleanup answers: retire the standalone downloader and balance-refit, fix stale references
- TODO: #2673 Freeze Tag: the last fighter's reveal as a short popup, no countdown
- TODO: #2676 Camouflage atlas: MM-25 stitched at its own scale
- TODO: #2675 Site: Skhid-get.bat link says it is for blocked downloads
- TODO: #2680 Patch 211: the world of a tick, so the desync capture gets the split's own tick
- TODO: #2678 Prompts name the bound key, in the player's language (patch 212)
- TODO: #2681 AGENTS.md: the full tools/check only for a release
- TODO: #2683 Rooms: four vote cards; every version of a map one map on the cards
- TODO: #2685 equipment-069@6: the Snow-20 vest and pants take a camouflage
- TODO: #2686 Rudnya's sitting skeleton's cap flies off when shot
- TODO: #2687 exo-camo@1: the Duty and Freedom exoskeleton bodies take a camouflage
- TODO: #2689 Apply progressive wear to combat artifacts
- TODO: #2691 stk2-camo@1: the STK2 jackets and trousers take a camouflage
- TODO: #2693 armour-camo-069d@1: 0.69d's camouflage maps for the seven pieces without them
- TODO: #2690 Stats: Maps and Modes boards (side win rates by map and mode, mode popularity)
- TODO: #2697 School's vodka bottles shatter into shards
- TODO: #2694 Red dot flicker: no hi-Z occlusion for first-person surfaces (patch 213); unfaded collimator reticle (weapon-modules@8)
- TODO: #2593 Rudnya (v0.69) @8: the sun's colour as the game reads it
- TODO: #2682 three-maps-021-lighting@15: Rudnya (v0.69)'s shade as 0.69d shows it (0.26g's tone curve is 1 - 2^(-x))
- TODO: #2699 Oxygen Rush: the boosted countdown in the hud's own blue, not Spring's flat blue
- TODO: #2700 Mode notices: only in each account's first three matches of the mode
- TODO: #2704 Number decals: Number 1 to 1000, given by account id
- TODO: #2701 wiki: index as picture tiles, sections in play order
- TODO: #2703 Wiki simulators: the weapon's Dispersion roll, on its base spread
- TODO: #2710 Artefact wear: the power switch shows once the copy is on cooldown
- TODO: #2707 Second sights: the scope's overlay by the switch's effective aim (the gun no longer vanishes on the way back)
- TODO: #2709 Freeze Tag notice: shorter, 20 s on screen
- TODO: #2558 Scopes: the idle optics' glass, dark coated glass you see through (pack weapon-modules@9)
- TODO: #2711 Snufkin, Bottled fumo and Neco-Arc decals: sold for 10,000,000 silver each

## 23 Nov, 17:56 — TODO: the owner's words (update required)

<!-- Revision 73 (026g-rev73), released 2026-11-23 17:56 UTC. To be worded for players; what it shipped: -->

- TODO: #2549 Wiki skills in every language (a built page filled at request time)
- TODO: #2550 Maps tab in every language
- TODO: #2551 Damage calculator in every language
- TODO: #2548 Wiki simulators: a burst's bullets take the camera's wobble of the step before
- TODO: #2568 death-sound-021d@2: the corpse-shot sound is the scream alone, no body drop
- TODO: #2569 Patch 199: the lobby is given the kit it shows whole, in one call (rev72 pocket-item regression)
- TODO: #2573 Item cards: every built-in line in one order, the tank skills' too
- TODO: #2575 Wiki maps: Artifact Hunt and Freeze Tag
- TODO: #2572 Artifact Hunt on the ported maps: the stock level's own points, not the batteries' (artefact-hunt-maps@3)
- TODO: #2574 Patch 132: the camera before the start never inside the character (0.75 m, as 0.69d)
- TODO: #2577 Oxygen Rush: the tank's countdown in Spring's blue while the boost runs
- TODO: #2266 Route check: 64 KiB each way per protocol
- TODO: #2580 Courier: carry artefacts from a kit left alive (round modes' kit switches)
- TODO: #2576 VSSK Vychlop and SV-1367 Dusk: damage 1.75 -> 1.1; 12.7x54 PT faster
- TODO: #2581 Weight at level 15: Packrat −3 % a rank, Athlete +1 kg a rank, carry-limit rolls halved
- TODO: #2322 Automatic route: the relay only when direct really fails
- TODO: #2582 Artifact Hunt: a death respawns in the wave the timer shows
- TODO: #2583 Artifact Hunt: no respawn modifier in the waves
- TODO: #2584 Updater: the launcher's PLAY closes games this folder left running
- TODO: #2074 Patch 149: a key per item type uses it (artefacts, medicines, grenades, trap, oxygen tank)
- TODO: #2586 Weight values keep their types: carry-limit rolls +1/+1/+2/+2/+3 kg
- TODO: #2587 Patch 202: a line in the patches' log when the game cannot take the mouse
- TODO: #2590 Options > Controls: related keys together
- TODO: #2554 Rudnya (v0.69) @6: each fill light's own 0.69d facing, three-maps-021-lighting@13
- TODO: #2579 Rudnya (v0.69) @7: fill-light boxes and cylinders as 0.69d draws them, blends by their own technique; three-maps-021-lighting@14
- TODO: #2592 Settings > Controls > Bindings: the keyboard, the mouse and every binding in the Settings' skin
- TODO: #2596 Controls tab: the lobby's keys on the right for reading; the Bindings window match-only
- TODO: #2595 Wiki: artefacts page
- TODO: #2589 Artifact Hunt: the carrier shown on the minimaps alone
- TODO: #2598 Content: Snufkin and Snufkin sitting decals (not sold)

## 23 Nov, 04:20 — TODO: the owner's words (update required)

<!-- Revision 72 (026g-rev72), released 2026-11-23 04:20 UTC. To be worded for players; what it shipped: -->

- TODO: #2438 Courier: the dead kit's artefacts found in its slots (they never moved)
- TODO: #2439 Freeze Tag: only the frozen stop in the pause between rounds
- TODO: #2443 Modes page: fewer lines (rooms, Roulette)
- TODO: #2440 Artifact Container: a kit's slot made a pocket again by a click
- TODO: #2468 Patch 101: a foot step in a state with no foot material is dropped (crash in step_manager::on_step)
- TODO: #2469 Patch 193: material_pair takes an id past its 128 materials as the default (no read past its tables)
- TODO: #2474 Stats: a weapon's kills per minute
- TODO: #2472 Updater: a patch download that broke off goes on from its bytes
- TODO: #2473 Updater: a slow address is left for the fastest one, from the bytes on disk
- TODO: #2478 Artifact Hunt: the next respawn wave beside the match time
- TODO: #2479 The score bars start from the match's own score (Freeze Tag, and every mode at a match's start)
- TODO: #2422 The ported maps' ambient occlusion at native strength (ported-maps-ao-1, london-v042@7, london-v032@4)
- TODO: #2490 Patch 195: a use's progress bar ends with the use (stuck "Progress" bar after a death)
- TODO: #2451 Patch 192: a damage zone and its players out of step no longer move memory
- TODO: #2455 Freeze Tag: the pause's countdown with the kits, and no view drift after a thaw
- TODO: #2477 Technical skills: Last Gasp becomes Oxygen Rush, after 20 s of tank use and at its run-out (simulation and world-format change)
- TODO: #2493 Technical skills: a Bear Trap trap takes 1.5 pocket units, three in five (simulation change)
- TODO: #2495 Crash reporter: an Open folder button that shows the saved report
- TODO: #2494 Stats: the leaders' names are not cut
- TODO: #2475 Grenade markers: teammates' smoke and toxic smoke get their own marks (patch 194)
- TODO: #2480 Technical skills: Tank Container (445), an artifact container with an oxygen tank (simulation change)
- TODO: #2496 London (v0.32): the red team's spawns at the owner's picks, facing the way out
- TODO: #2476 Deep Pockets and Supply Pocket: a kit's pocket made the second weapon slot again by a click
- TODO: #2491 Training Camp: the team project as day_tdm, a name the client loads (map 212 crash)
- TODO: #2442 Patch 191: a kill made in a re-simulation keeps its kill marker
- TODO: #2444 Patch 100: flush a stopped voice only after the running processing pass (Wine sound loss)
- TODO: #1576 Patch 132: the camera before the start stays out of the walls
- TODO: #2500 Technical skills: a Toxic Smoke grenade takes 1.5 pocket units (simulation change)
- TODO: #2505 Freeze Tag: the frozen glow covers the whole body
- TODO: #2507 Freeze Tag's rounds end and start as Artifact Hunt's, by its code
- TODO: #2509 Rooms: the big-pool draft test sized from the pool's pieces (fails on main)
- TODO: #2508 Ragdoll death camera: stay in the head, out of walls
- TODO: #2512 Client patches: generated files are made by the build, not committed
- TODO: #2513 Ragdoll: the fingers let go of the grip
- TODO: #2514 tools/test-build: a part whose build failed is FAILED, and copies nothing
- TODO: #2518 Freeze Tag: a player's saved tag by its state, not team + 2 (srp-validate's clippy)
- TODO: #2454 Site words: Russian and Belarusian
- TODO: #2520 Generated files: the exe's inputs in one place, builds without an arena need no toolchain
- TODO: #2452 Site words: Polish, Czech, Croatian, Serbian
- TODO: #2453 Site words: German, Finnish, Hungarian
- TODO: #2521 Crash reporter: keeps the newest ten crashes' files
- TODO: #2377 Artifact Hunt: the same box on every base (artefact-hunt-maps@2)
- TODO: #2522 Site words: every language must have every text (the test names what is missing)
- TODO: #2523 Freeze Tag: the rule's saved bytes at their documented places (the writer shifted every field since #2507)
- TODO: #2519 Patch 196: a shot into a corpse plays 0.21's death sound there and puts its player in the dark
- TODO: #2527 Web server: the history tests expect a match's mode_url
- TODO: #2528 World round trip: the four codec sites of patches 115 and 122 named with their checks
- TODO: #2529 Patches crate: Clippy clean again, and its own check row
- TODO: #1554 AGENTS.md: a clear safe/unsafe boundary, and work holistically
- TODO: #2533 Rudnya (v0.69) @5: smoothness maps drawn as maps, the blends' own numbers, 0.69d's cut of a blend by its second layer
- TODO: #2096 Free for All: with few players, respawn near someone (30 m away first)
- TODO: #2536 Patch 83: the taskbar goes under a fullscreen game after Alt+Tab (Windows)
- TODO: #2531 vostok-layout: compare with the released map as it is since revision 57
- TODO: #2539 Updater tests: play_skhid.bat without a language, and the patch suite in updater-replays
- TODO: #2532 build-content's callers: the step API of #2355 and #2382
- TODO: #2526 Squads: a squad made in a room brings its new mate in
- TODO: #2524 re-kit: the animation player's tree and mt_draw's tick of a not alive player
- TODO: #2541 The FFA point checkers join the srp workspace: no lock of their own to go stale
- TODO: #2516 Ragdoll: a shot into a corpse's head takes its helmet off
- TODO: #2542 Wiki simulators: a shot's three motions (recoil, camera wobble, gun kick), the view from the side and a custom gun
- TODO: #2545 stats-page: the stats page's browser check in tools/check
- TODO: #2546 v021d-weather: the day-source export by rule, the donor from its db, lamps with cube maps, the listed lighting pack
- TODO: #2547 Wiki weapons and simulators in every language (built pages filled at request time)

## 22 Nov, 13:29 — TODO: the owner's words (update required)

<!-- Revision 71 (026g-rev71), released 2026-11-22 13:29 UTC. To be worded for players; what it shipped: -->

- TODO: #2431 FFA Roulette: its name does not show its level band
- TODO: #2432 Release: --end-bot-and-private-matches waits for the normal matches only
- TODO: #2434 Freeze Tag: the last one standing is shown only with two teammates frozen
- TODO: #2435 Freeze Tag and Artifact Hunt: an entering place always spawns at its entry (the rejoin crash)
- TODO: #2436 H&K G3SG/1: a 10-round magazine, more recoil, less stopping force
- TODO: #2437 Freeze Tag: frozen teammates ice blue on the maps and over heads

## 22 Nov, 10:52 — TODO: the owner's words (update required)

<!-- Revision 70 (026g-rev70), released 2026-11-22 10:52 UTC. To be worded for players; what it shipped: -->

- TODO: #2430 Freeze Tag: the HUD gets all six values; 1 v 1 players off each other's map

## 22 Nov, 09:46 — TODO: the owner's words (update required)

<!-- Revision 69 (026g-rev69), released 2026-11-22 09:46 UTC. To be worded for players; what it shipped: -->

- TODO: #2318 Antitoxin: a hit no longer stops it, and it lasts 15 s
- TODO: #2320 Stats: boards sort by their headings, no Level, item icons in the favourites
- TODO: #2316 Decals on the STK2 jackets, trousers and exoskeleton bodies
- TODO: #2308 Site: the game's eleven languages; its names in each, a picker in the header
- TODO: #2309 Site: its own words in per-language files (English in the code, the rest in words/)
- TODO: #2312 Per-weapon counts: client patch 165, the world's block, the match result
- TODO: #2313 Per-weapon stats: the history's tables, the API and a player's Weapons list
- TODO: #2323 Stats: leaders to 20 or 50, players past fifty, averages from 5 matches, match teams sort, the account's id
- TODO: #2324 Stats: name history (kept names, on the player's page, found by search)
- TODO: #2325 Patch 166: a part of a tick moves a body at rest
- TODO: #2327 A bake used and not saved is not listed
- TODO: #2329 Patch 167: no white hit marker for a hit through a wall
- TODO: #2330 Artefact tree: Courier (534), the dead kit's artefacts come along to the next kit
- TODO: #2331 Tests: no data-repeat tests
- TODO: #2340 Patch 169: the forward effects draw as 0.44a5's
- TODO: #2334 build-content: the battery rule's unchecked reads (walker twins, each place's collision_geometries) are present in every map project
- TODO: #2350 Rudnya (v0.69) @4: the map through 0.69d's own data, and 0.69d's metering (three-maps-021-lighting@10)
- TODO: #2332 A part of a tick walks, and says a player's speed, as a whole tick does (patch 168)
- TODO: #2294 Shots in sights and scopes as 0.45a6 shows them: the aim aligned to the idle pose (patch 172), 0.45a6's fire clips (shot-kick-045@1)
- TODO: #2347 World corpus: retired/, for recordings main's content no longer matches
- TODO: #2351 Faster builds: the exe in 5 s, the dev shell in 0.2 s, quicker movies; tools/dev and tools/test-build
- TODO: #2352 Patch 173: armour penetration does not fall with distance
- TODO: #2355 build-content: steps cached by the bytes they read; --delta-from micro-patches for local tests
- TODO: #2354 Console and logs without the lines that tell nothing (patch 174)
- TODO: #2358 Patch 175: every wall costs a bullet something, k = 1 - (A / P)^2
- TODO: #2356 Captures straight into a map: srp-map-sur, patch 176 (SKHID_CAPTURE), capture.py
- TODO: #2359 Patch 167: white hit marker through glass, foliage and cloth (armour 0 is not a wall)
- TODO: #2307 Weapon attachments: scopes, muzzle devices and grips as one system after 0.69d's modules
- TODO: #2360 Wiki: drop the calculator hash test
- TODO: #2361 Patch 177: a hit that takes health breaks the breath hold
- TODO: #2357 Station in Free for All, spawns by the spawn rule
- TODO: #2293 London is "London (v0.32)"; the lists show the 0.32 and 0.42 Londons after the 0.21 maps
- TODO: #2346 London (v0.42): 0.44a5's reworked London as a map of its own (maps 290-298), with patch 169's forward effects
- TODO: #2349 London (v0.32): the live London's maps play 0.32a4's own projects, with the owner's spawns, picks and breakable lamps
- TODO: #2363 Freeze Tag (mode 12) and Artifact Hunt (mode 13)
- TODO: #2364 FFA: Saloon (Winchester) back to 5 %
- TODO: #2365 Rooms: an open room whose match has no place left is full; its newcomers queue
- TODO: #2362 Lobby: attachment filters with their own icons, Appearance in the weapon menu, attachment stats as bonus lines and in Alt
- TODO: #2367 Freeze Tag and Artifact Hunt on every team map
- TODO: #2366 Patch 178: the ported Londons' grass lit through by the sun, as in 0.44a5 and 0.32a4
- TODO: #2370 build-content --delta-from: the server game data on a large delta too
- TODO: #2369 Training Camp: Team Deathmatch and Freeze Tag, every team from the Free for All points
- TODO: #2371 Artifact Hunt's London configs name their build (srp_build): main's server refused its game data
- TODO: #2372 Research: School's second layout (maps 500-502)
- TODO: #2373 Patch 179: a shot ends the shooter's protection
- TODO: #2374 Rooms: a pool of 512 entries (333 maps cut at 256 dropped both Londons and every map after the 0.21 ones)
- TODO: #2376 Artifact Hunt: the hunt forgotten when its match's scene is left
- TODO: #2375 Research, School's layout B: cover at the three units
- TODO: #2378 Patch 182: a streamed texture with no free slot of its size takes a smaller one
- TODO: #2380 The technical tree: the fourth skills tab (exe patch 180)
- TODO: #2382 build-content: a lobby code edit rebuilds in seconds with --delta-from
- TODO: #2379 Distance detail: sun shadows follow High and Maximum
- TODO: #2383 Forest Protection: its smoke in the carrier's own first-person view too
- TODO: #2385 London (v0.42) version 2: the donor's own switch sets, the rain's empty texture left out
- TODO: #2384 Research, School's layout B: the two halls' cover
- TODO: #2386 Freeze Tag: frozen players' names ice blue in the Tab list
- TODO: #2390 Military Warehouses: Free for All with a twist only
- TODO: #2389 Patch 54: a press that fires an artefact restarts its kind's cooling copies' cooldown
- TODO: #2381 FFA: Roulette, everyone the same random hand of three kits from one level band
- TODO: #2387 Fire Station: the west roof ramp drawn as planks (stalker-maps-2@5)
- TODO: #2396 Patch 182: texture_pool's log line no longer overflows its pieces
- TODO: #2395 Release: new patches also go to Dropbox, its address before the patches server's
- TODO: #2399 Medical tree: own icons for the drug skills and Additional Medicine
- TODO: #2398 Brazilian Portuguese: the game's twelfth language, and the site's
- TODO: #2401 Roulette: one gun a kit, and a pistol hand now and then
- TODO: #2403 Rooms: every vote card draws from the whole pool, one free-for-all at most
- TODO: #2402 Site: drop the equipment page's intro texts and "small" from the home page
- TODO: #2404 Site: Skhid-get.bat under the download button, no .torrent and magnet links
- TODO: #2391 Launcher patch 17: a download says which file of how many, "(5/69)"
- TODO: #2407 Freeze Tag: a team frozen whole with nobody on the other side draws
- TODO: #2409 Release lists: every patch and the game's archive get their Dropbox address
- TODO: #2388 London (v0.42) version 4: the donor's programs of every pass; sets without programs take the nearest players' set
- TODO: #2394 tools/test-patch: a test patch of only the changed files, in a minute
- TODO: #2392 The Room: camp @21, lit by rule from 0.69d's own data (lighting @11)
- TODO: #2397 Patch 183: the g-buffer's parallax constants as 0.44a5 sets them
- TODO: #2393 London (v0.32) version 2: the donor's own switch sets, missing textures and windless meshes by rule
- TODO: #2405 London (v0.42)@5, London (v0.32)@3: London's profile on the rain too
- TODO: #2400 Lamps: a broken tube lamp's room probe keeps only its share without the lamp
- TODO: #2411 mode-maps/make.py: stable Freeze Tag and Artifact Hunt ids (ids.tsv)
- TODO: #2410 Tactical reload for the Vikhr, SR-2M, UMP-45, AEK-919K, PPSh, Vepr and SVU-A (pack tactical-clips-rebased-069@1)
- TODO: #2412 Lamps: a dimmed room probe is never darker than the rooms beside it
- TODO: #2414 London (v0.42): the battery mode on London's own spread of batteries
- TODO: #2416 Lamps: a weather's probe takes the day's lamp light out wherever light is left
- TODO: #2417 Drop the ammo top-up script: it was never run and will not be
- TODO: #2419 Skhid-get.bat: the bootstrap of the rev68 updater, built
- TODO: #2418 Patch 190: the hi-Z occlusion no longer drops probes and ambient lights, nor lights for a frame
- TODO: #2421 Wiki: Modes page (every mode and the FFA versions on one page)
- TODO: #2423 Wiki modes: no map lists; the match page's mode links to it
- TODO: #2408 Freeze Tag: thaw in 4 s, auto-thaw after 2 min, last one fighting on the map
- TODO: #2424 Wiki modes: Freeze Tag's auto-thaw and last fighter (#2408)
- TODO: #2425 Release 69 content: London (v0.42)@6, the Room as live, compare's server flag
- TODO: #2426 Stats: a player's skills, and player links by account id
- TODO: #2427 Release 69: the exe patches' self-test passes on main
- TODO: #2428 release.sh: the new patch's row is the one upload-patch published

## 20 Nov, 16:57 — TODO: the owner's words (update required)

<!-- Revision 68 (026g-rev68), released 2026-11-20 16:57 UTC. To be worded for players; what it shipped: -->

- TODO: #2258 Medical tree: the antitoxin's skills (Sharp Eye, Second Wind, Concentration)
- TODO: #2259 Rooms: maps by build (0.26, 0.11, 0.21, 0.69, STALKER)
- TODO: #2264 London evening's vine bushes: their dried-leaves material set, as 0.31a2
- TODO: #2269 London rain's sand over stones blended as 0.31a2 (sand_base_alpha_vc)
- TODO: #2263 Rooms: the create window starts with the last room's PIN typed
- TODO: #2272 Rooms: a private room is made by one request
- TODO: #2262 Rooms: a leave that ends the match still takes its member out of the room
- TODO: #2090 Lamps: a lit alarm lamp's red ambient light goes out with it
- TODO: #2092 Lamps: lit kerosene lamps break, their flame goes out
- TODO: #2094 London's campfires burn
- TODO: #2097 London's and Vector's lighting: three environment probe fixes
- TODO: #2270 re-kit: decal priority sort; 0.31a2's decal stage matches
- TODO: #2275 Lamps: kerosene lamps break on every map (Fort and Chemical Plant v0.21)
- TODO: #1588 Notes: DXVK's performance settings and why each stays at its default
- TODO: #549 Docs: distinguish London spawn-protection times by mode
- TODO: #1581 Add the Rust client transition plan and work log
- TODO: #1583 Notes: fullscreen refresh rate and DXVK's fullscreen exits
- TODO: #1112 Notes: the scopes work's handoff (paused 2026-11-02)
- TODO: #1274 docs: 0.69 pixel-correct shooting and backport assessment
- TODO: #1578 Notes: the OLTA resolve runs; why the Radar glass bricks show rows
- TODO: #468 docs: retail 0.69d0 netcode, prediction and hit feedback
- TODO: #472 docs: porting 0.69's netcode to 0.26g and srp (feasibility, phases, tick length)
- TODO: #467 Notes: retail Research markers and the stock artefact glow (folds #378, #379)
- TODO: #1835 Patch 146 notes: the partial sort and push_heap copies; one re-kit name for 0x1603B0
- TODO: #2072 re-kit: grass_cook::on_layers_loaded and its stack per grass instance
- TODO: #355 re-kit: pain regenerates through damage_model::tick (item regeneration bonus applies)
- TODO: #2298 Match history in srp.db, its API and the Stats tab (/stats)
- TODO: #2290 Updater and launcher: the relay route (auto / on / off), and why the server is not reached
- TODO: #2299 Stats: the day's leaders and the all-time totals
- TODO: #1544 Face choice: each account's face, chosen in the lobby, drawn by every game
- TODO: #2300 Stats: a match's map with the rooms' own picture of it
- TODO: #2301 Sign-in screen: no VPN advice when the server can't be reached
- TODO: #2303 Face choice: a stray file removed, a lost choice asked again
- TODO: #2302 Stats: all time as the other tables, fewer lines; the header's short tagline
- TODO: #2304 Stats: a match's replay from its page
- TODO: #2305 Stats: a map's picture leads to the map, as its name does
- TODO: #2306 Relay: the site's name on the relay is playskhid.link

## 19 Nov, 14:50 — TODO: the owner's words (update required)

<!-- Revision 67 (026g-rev67), released 2026-11-19 14:50 UTC. To be worded for players; what it shipped: -->

- TODO: #2178 Chemical Plant v0.21: day, rain and evening
- TODO: #2213 London in rain and evening: maps 276-281 (pack london-weathers@3)
- TODO: #2224 London's probes as 0.31a2: reflection-only windows, specular 1.2, box projection per probe, authored shapes
- TODO: #2235 London's cupboards wood-brown, as in 0.31a2 (pack london-textures@1)
- TODO: #2236 London drawn with its own build's tone curve (three-maps-021-lighting@9)
- TODO: #2210 Relay: peers are identified by address and route
- TODO: #2253 Content: Flag of Kosovo and Coat of arms of Kosovo decals

## 18 Nov, 19:54 — TODO: the owner's words (update required)

<!-- Revision 66 (026g-rev66), released 2026-11-18 19:54 UTC. To be worded for players; what it shipped: -->

- TODO: #2159 Record revision 64 test patch baseline
- TODO: #2162 Publish torrent downloader with tracker and peer diagnostics
- TODO: #2163 Add automatic regional relay fallback with native UDP forwarding
- TODO: #2164 Relay: a probe, a reset sign-in or an idle client no longer takes the service down
- TODO: #2165 Patch 150: the game shares by BitTorrent in matches too
- TODO: #2166 Black Market Medkit: heals in 1 s (2 s to activate as before)
- TODO: #2167 Patch 58: kit keys pick nothing for 1 s after the kits appear
- TODO: #2168 Chemical Plant v0.11: a picture of its own
- TODO: #2170 The five 0.21 maps in day, rain and evening, drawn the 0.21 way
- TODO: #2171 Patch 158: the eye's ray goes through leaves
- TODO: #2169 Relay: the site under the relay's own name (playskhid.link)
- TODO: #1543 Patch 122: room for 32 particle effects in each presenter, no entry past a full list (crash at 0x2ACC7F)
- TODO: #2172 Patch 158, reviewed: the leaves' ray keeps its own filter; a surface under a leaf is met
- TODO: #2174 simulation_changes.tsv: one next row for the two pending changes

## 17 Nov, 16:28 — TODO: the owner's words (update required)

<!-- Revision 64 (026g-rev64), released 2026-11-17 16:28 UTC. To be worded for players; what it shipped: -->

- TODO: #2142 AKMSU optics stay on the gun: weapons-069@19, scope-fits@13
- TODO: #2143 Patch 157: Ctrl+V pastes into the console's line
- TODO: #2145 Patch 156: collision fill (translucent surfaces) and room for 131072 lines
- TODO: #2144 Patch 125: the game sends its code blocks that are no module
- TODO: #2150 Updater: with torrent on, don't wait on an unreachable site; HTTPS whenever it answers
- TODO: #2151 Vostok v0.21: no sky seam where the mountains meet the terrain
- TODO: #2146 Patch 107: the console types the keyboard layout's text, as the chat
- TODO: #2148 Patch 158: the first-person eye stays out of the level's surfaces
- TODO: #2152 Wiki: Simulators section (recoil and spread by aim, stance, skills, gloves, arms)
- TODO: #2149 Patch 159: the console's output scrolls
- TODO: #2153 Patch 85: a bullet record whose shooter has no gun in its slot is not made
- TODO: #2141 Run logs in game\logs; the old ones deleted
- TODO: #2154 Add Croatian game localization
- TODO: #2157 Port three 0.21 maps and preserve original lighting across five day maps
- TODO: #2158 Use the patch server by default for releases

## 17 Nov, 00:33 — TODO: the owner's words (update required)

<!-- Revision 63 (026g-rev63), released 2026-11-17 00:33 UTC. To be worded for players; what it shipped: -->

- TODO: #2139 Tab list, names only: long names no longer cut
- TODO: #2138 Mamayev Kurgan: the tunnel top open to players
- TODO: #2130 Patch 156: console command `collision` draws the level's collision geometry

## 16 Nov, 14:53 — TODO: the owner's words (update required)

<!-- Revision 62 (026g-rev62), released 2026-11-16 14:53 UTC. To be worded for players; what it shipped: -->

- TODO: #2093 Patch 151: a gun-stock hit disarms a trap
- TODO: #2107 Voice: two push-to-talk keys, the radio's (team) and the 10 m voice's (everyone near)
- TODO: #2108 Voice: steadier sound (quiet microphones raised, a limiter that turns the mix down, a deeper capture queue, Opus FEC)
- TODO: #2111 Voice: the listener's game brings every speaker to one loudness
- TODO: #2113 Patch 152: F11 saves a screenshot, F12 one without the interface
- TODO: #2112 Voice: "Microphone sensitivity" is gone (the listeners' games level every speaker)
- TODO: #1841 Torrent downloads: signed torrent in the ZIP, the site's links, the bootstrap, the updater's BitTorrent by libtorrent
- TODO: #2115 Voice: a wall between two players makes the 10 m voice quieter and dull
- TODO: #2117 Rank badges: end-game price ladder (Alpha 100M)
- TODO: #2118 Voice: the nearby voice falls to nothing at 12 m
- TODO: #1846 Battery hit: strike with a carried battery (ram and shove)
- TODO: #1860 STALKER maps: Fire Station in Free for All (Dark Valley, Vehicle Station, Sports Center held)
- TODO: #2119 London Free for All spawns at the owner's picks
- TODO: #2121 Patch 153: a step in water wades (pack water-steps)
- TODO: #2123 Fire Station Free for All spawns at the owner's picks
- TODO: #2124 Snow-20: vest, pants and gloves match the Sniper set
- TODO: #2125 Step sounds: dry leaves step as the default step, as 0.69d
- TODO: #2128 Patch 153: a step finds what the capsule rests on (thin walkways, rails)
- TODO: #2131 Patch 153: a step on a miss sounds on what the capsule touched, as 0.69d
- TODO: #2132 Release: the torrents' signing public keys (live and test)
- TODO: #2133 Chemical Plant Free for All spawns at the owner's picks
- TODO: #2135 Dev shell: the Microsoft libraries' hash as Microsoft serves them now

## 15 Nov, 21:20 — TODO: the owner's words (update required)

<!-- Revision 61 (026g-rev61), released 2026-11-15 21:20 UTC. To be worded for players; what it shipped: -->

- TODO: #2078 Winchester 1894: damage 0.94, two body hits through every armour
- TODO: #2079 Training Camp: no map theme
- TODO: #2083 Training Camp: its bonfires burn (the game's own fire zone)
- TODO: #2080 Shop: "Hide owned" remembered with the account
- TODO: #2084 Training Camp minimap: the three trucks in their gateways
- TODO: #2085 Training Camp Free for All at the owner's 47 picks; the map test's counts brought to the data
- TODO: #2086 Vostok Free for All: a spawn on the checkpoint's roof, and roofs walkers stand on
- TODO: #2095 Complete 0.69 scope coverage and fix attachment alignment

## 15 Nov, 16:26 — TODO: the owner's words (update required)

<!-- Revision 60 (026g-rev60), released 2026-11-15 16:26 UTC. To be worded for players; what it shipped: -->

- TODO: #1714 Patch 70: the baked textures' folder holds 3 GiB, the list grows, the oldest let go first
- TODO: #1849 Artefact tree: row V at 17 points
- TODO: #1865 Read a target shown with its clan tag as the player
- TODO: #1848 Rooms: any public queue of three opens another room
- TODO: #1876 Voice: take a seat's datagrams from its network, not only its exact IP
- TODO: #1844 Keep every item's built-in bonuses in one order, ammo bags first
- TODO: #1871 Free for All: Experimental Pool, School and Vostok (with its ports) spawns at the owner's picks
- TODO: #1877 Freedom suit: hip-fire accuracy in place of stamina regeneration
- TODO: #1908 Free for All: Mamayev Kurgan (native and v0.21) spawns at the owner's picks
- TODO: #1851 Voice: the whole mix 6 dB louder before its limiter
- TODO: #1887 Patch 144: the Settings' Game slider lowers the game's sounds, not the music or the voice chat
- TODO: #1924 Free for all: choose from a map's whole team-2 group, up to 128 points
- TODO: #1920 Free for all: never respawn at one of the last two points
- TODO: #1967 Settings: hit marker list (All, Kill marker only, Hidden)
- TODO: #1964 Every run's logs in files of their own (patch 147, updater, crash reporter)
- TODO: #2021 Voice: opponents within 10 m hear the plain voice in every mode
- TODO: #2022 Hit marker list: Kill marker only shows the whole kill marker
- TODO: #1999 Patch 148: an empty shot is not logged
- TODO: #2056 Voice: an opponent's speaker in the talking list is pale red
- TODO: #2060 Voice list: a name never a key of an object
- TODO: #2061 Rooms: "(owner)" only in a private room
- TODO: #2055 Updater: PLAY stays off under 5 GB free on the Documents drive
- TODO: #1854 Winchester and Colt level 10 and pricier; Saloon 20 % in two variations; Racket's AK-74N in level-10 rooms; no twists in private rooms
- TODO: #2063 Rooms: each card picks a map, then its weather (every map alike)
- TODO: #2067 Drop Windows 7: client programs on i686-pc-windows-msvc
- TODO: #2066 FFA: Saloon (Winchester) by name, Saloon 5 / Winchester 15; STALKER maps last in the create window
- TODO: #2071 Rooms: each card draws its mode, map and weather from pools (no mode or map twice)
- TODO: #2075 Racket: clips of the gun's own ammo unless the kit already holds that ammo

## 14 Nov, 15:39 — TODO: the owner's words (update required)

<!-- Revision 59 (026g-rev59), released 2026-11-14 15:39 UTC. To be worded for players; what it shipped: -->

- TODO: #1635 Voice: speech 6 dB louder with a soft limiter, the radio's static a quarter
- TODO: #1780 Rooms list: the member panel never shows who is on which side
- TODO: #1781 Weapon pickup: a late joiner cooks a departed donor's gun before the load
- TODO: #1782 Voice: directional within 15 m, radio past it, near level as revision 58
- TODO: #1783 Voice: in a free-for-all everyone hears everyone (stacked on #1782)
- TODO: #1785 One-off release script: 1000 rounds of every ammo type for every account
- TODO: #1787 Military Warehouses: not played, its Free for All row out of the dictionary
- TODO: #1788 Wiki maps: Free for All with its spawns, and the maps played in it alone
- TODO: #1795 Freedom exoskeleton: lighter, two ammo bags, top mobility rows
- TODO: #1794 Colt Python: a level-14 pistol, one hit to the head and two to the body
- TODO: #1799 Colt Python: damage falls to 70 % at the most
- TODO: #1804 12.7x54 PT: the bullet 50 m/s faster (370)
- TODO: #1796 Freedom exoskeleton: armour 88, 17 kg, more slots, and built-in bonuses for the rolls it lacks
- TODO: #1806 Duty exoskeleton: 22 kg, two item slots and ammo bags, three gun rows built in
- TODO: #1793 Ported maps: stock film grain; the STALKER maps' sun, matte grass and stock ambient occlusion strength
- TODO: #1802 STALKER maps: loading pictures captured again, with grass
- TODO: #1811 Larkspur's activation heals every body part
- TODO: #1809 Military Warehouses: played again in Free for All (revert of #1787)
- TODO: #1812 Skills: Brothers in Arms a tier-1 single point of -50%; Battle stance +4% a rank
- TODO: #1798 STALKER maps: bushes rustle under a walker's feet
- TODO: #1790 Training Camp: Free for All inside the base's fence, a truck in each gateway, spawns on the raised floors
- TODO: #1801 Voice: plain and from its side under 10 m with a gentle fall, the radio from 10 m
- TODO: #1815 Voice: the plain voice 1.5 times louder, the radio's static at the live level
- TODO: #1803 Options: test the microphone (10 s recorded, then played back)
- TODO: #1792 London Free for All: no spawn on the rotunda's third storey
- TODO: #1817 docs: document GE-Proton11-7 WoW64 startup setting
- TODO: #1818 Sniper pants: their pocket size +1 back
- TODO: #1819 Free for All: half a second of spawn protection on every map
- TODO: #1820 Training Camp: its own map theme (music@2)
- TODO: #1821 Exoskeletons: eight built-ins, the client's most; refuse more
- TODO: #1823 Lobby: the stock Fix button is not in the movie at all
- TODO: #1816 Inventory: Sell duplicates in the Fix button's place
- TODO: #1824 Free for All: the cover rule, no spacing between spawns; Rudnya at the owner's 56 picks and 4 roofs
- TODO: #1827 Free for all twists: Racket (sniper rifles and silenced guns become an AK-12)
- TODO: #1828 Free for all twists: Cowboy ("Showdown"), everyone a Colt Python, 10 %
- TODO: #1829 Free for all twists: Cowboy is "Saloon" (Салун), not a duel
- TODO: #1822 Options: choose the microphone; the greyed PTT checkbox gone
- TODO: #1826 Free for All: every other map's spawns by the cover rule (stacked on #1824)
- TODO: #1830 Free for all twists: every life has its ammo, the twist's ammo never charged
- TODO: #1834 Patch 146: the grass sort's comparator sums the distance in one order
- TODO: #1836 Free for all twists: Racket's ammo the simplest way, its arms read once
- TODO: #1837 FFA twists: named "FFA: Racket" and "FFA: Saloon", tickable in private rooms
- TODO: #1839 Microphone list: a pick takes effect at once, Apply saves it
- TODO: #1840 Racket: one AK-12 magazine per free ammo bag

## 13 Nov, 12:31 — TODO: the owner's words (update required)

<!-- Revision 58 (026g-rev58), released 2026-11-13 12:31 UTC. To be worded for players; what it shipped: -->

- TODO: #1764 World check: a held artefact's slot is an artefact slot, its amount at most its item's uses
- TODO: #1765 Patch 115: weapon animation indices stay in their tables
- TODO: #1763 Chats: a player's name, tag or line never read as markup
- TODO: #1773 Silver: 30,000 for finishing a match, and kills pay twice
- TODO: #1774 Free for All: no player limit of its own, the room's (20 at the most)
- TODO: #1772 Training Camp: half the perimeter spawns to the centre, more on the islands
- TODO: #1775 Training Camp minimap: the whole ground framed on the crater, fading out
- TODO: #1776 Free for All: half the perimeter spawns of 16 maps to their centre

## 13 Nov, 03:04 — TODO: the owner's words (update required)

<!-- Revision 57 (026g-rev57), released 2026-11-13 03:04 UTC. To be worded for players; what it shipped: -->

- TODO: #1652 Lobby chat tab: raise a covered chat window, hide one on top
- TODO: #1653 Lobby: a press in the inventory puts the chat windows under it
- TODO: #1672 Fix v0.11 Radar tire streaming and terrain rendering
- TODO: #1683 Open .sur files with Skhid and explain missing replay errors
- TODO: #1685 Report executable hashes and collect verified files over match connections
- TODO: #1029 Anti-AFK: kick idle players and apply daily bans
- TODO: #1690 Restore Vostok anomalies, add Research and spread battery spawns
- TODO: #1693 Refresh stale world corpus and repair native validation tooling
- TODO: #1701 Enforce unique nicknames and reject Cyrillic lookalikes
- TODO: #1704 Add live nickname renames to the admin panel and moderation script
- TODO: #1705 Store player reports and praise instead of returning database errors
- TODO: #1715 Players' weapon requests: Ash-12, 9A-91, SR-2M, PP-2000, MP7 buffs; H&K 416 and M4A1 side kick
- TODO: #1711 Cascade shares Onyx II and Larkspur II
- TODO: #1719 Calculator: recovery with every bonus, each one a toggle, in any mix
- TODO: #1713 Rename shared nicknames in schema step 8 so srp starts on an existing database
- TODO: #1708 Anti-AFK: SRP_ANTI_AFK=0 turns it off
- TODO: #1718 Do not collect the release's own executable
- TODO: #1722 Patch 125: the size and SHA-256 of an over window's exe file
- TODO: #1721 Calculator: item tiles say what they do on hover; Forest Protection on the target
- TODO: #1732 Add Free for All with solo spawns, kill standings and winner-only rating
- TODO: #1724 Sign-up: a taken name gets the account id after it instead of a refusal
- TODO: #1725 Distance detail docs: Maximum does not turn texture streaming off
- TODO: #1738 Rooms: the vote's third card is a free-for-all, Blackout back in the pool
- TODO: #1739 Patch 125: an exe file is asked its size before it is read
- TODO: #1744 Add FFA to STALKER maps and contain Training Camp in the crater
- TODO: #1740 Weapon camouflage: baked files named by a hash of their name
- TODO: #1741 Free for All has no team chat
- TODO: #1748 Weapon camouflage: a baked file's name only of what is baked
- TODO: #1750 Free for all: no ammo zone serves anyone
- TODO: #1751 STALKER maps: Free for All only, Team Deathmatch not offered yet
- TODO: #1756 Free for All on its own maps without ammo crates; no exe resupply rule
- TODO: #1599 Patch 115: a dead selector's death animation stays in its set's lists
- TODO: #1762 Make replay key frames only of worlds the match server took
- TODO: #1761 Voice: take only what the games' encoder makes, hold a loud speaker, rest after 30 s
- TODO: #1766 Self-test: weapon camouflage's section holds the build's bake_name entry

## 11 Nov, 21:59 — TODO: the owner's words (update required)

<!-- Revision 56 (026g-rev56), released 2026-11-11 21:59 UTC. To be worded for players; what it shipped: -->

- TODO: #1611 Replays: take the mode's config from the game data
- TODO: #1612 Sign-in: srp's own cipher in place of TLS (patch 139)
- TODO: #1614 Replays: a late place's install is looked for from its prepare
- TODO: #1617 Module report (patch 125): loaded DLLs and overlay windows, logged by the match server
- TODO: #1619 DXVK: one AMD driver when a stale one loads too (patch 83)
- TODO: #1621 Lobby: Regeneration, Speed and Weight boxes evenly across the panel, equal side padding in each
- TODO: #1616 Replays: one end record in the body, so a seek plays to its target
- TODO: #1597 Patch 135: a replay shows the enemies: red dots, markers and names with Alt
- TODO: #1620 Patch 140: a replay's keys, one row a player, a followed player followed again
- TODO: #1613 PPSh-41 Drum: the drum straight in the magazine well (weapons-069@16)
- TODO: #1622 Weapon camouflage: the gun keeps its own relief, not the cloth's weave
- TODO: #1577 Patch 133: console command `where` prints the camera's place and look
- TODO: #1624 SR-3M magazine 30
- TODO: #1625 SR-3M magazine 30 in weapon-stats.tsv
- TODO: #1623 Blackout: Tab shows the player list (names only, no scores); Tab no longer stops the player
- TODO: #357 Team voice chat with shared Rust hooks and a versioned DLL ABI
- TODO: #1626 Music: a map's theme starts with its loading, not with the loaded map
- TODO: #1627 Patch 125: look at the windows over the game each minute of a match
- TODO: #1629 Music: 0.5 s fade-out when another track follows
- TODO: #1628 Cascade: teammates reached at activation keep the active to its end
- TODO: #1632 srp's image: copy client-voice, a member of the workspace

## 10 Nov, 15:43 — TODO: the owner's words (update required)

<!-- Revision 55 (026g-rev55), released 2026-11-10 15:43 UTC. To be worded for players; what it shipped: -->

- TODO: #1585 re-kit 0.26g: names of the hot functions in the rev54 FPS profiles
- TODO: #1598 World frame: seal the animation times-table under-read (op-0 and duration pops)
- TODO: #1336 Patch 121 (bake_async): the camouflage/decal bake does not wait for the GPU
- TODO: #1595 Patch 70: baked textures kept across releases and starts, the CRC-32 folded
- TODO: #1594 Hud: per-frame Scaleform work only on change
- TODO: #1592 Cut per-frame work of patches 76, 78, 85 and 94
- TODO: #1587 Make patch 109's artefact-skill hooks cheap
- TODO: #1589 Patch 134: shader constants cost the render thread less, the same bytes on the GPU
- TODO: #1593 Patch 137: texture streaming's per-frame bookkeeping in Rust
- TODO: #1590 Patch 136: the animation's sin, cos, atan2 and knot search, faster and the same
- TODO: #1591 Patch log: one kept handle, repeats counted, rotation; rollback lines once
- TODO: #1582 Lobby top bar: lay it out over wide screens without stretching it
- TODO: #1596 Patch 83: Vulkan drivers and layers of DXVK's GPU only, no AMD heap, the VRAM probe's driver let go
- TODO: #1600 Login: the background picture covers wide screens
- TODO: #1601 Lobby: a put fills the pocket, and a full pocket stays full
- TODO: #1603 Lobby top bar: the level-100 star sits on the level badge's place, without its ring
- TODO: #1604 Alt on armour: isolation with Resistance
- TODO: #1605 Lobby: no Autobuy box (autobuy always on), the Regeneration box beside Speed and Weight
- TODO: #1607 Profiler: the managed arena by resource class, Scaleform's heaps by name

## 9 Nov, 16:06 — TODO: the owner's words (update required)

<!-- Revision 54 (026g-rev54), released 2026-11-09 16:06 UTC. To be worded for players; what it shipped: -->

- TODO: #1457 feat(client): macOS support
- TODO: #1526 Wiki skills: levels, their formula and a graph
- TODO: #1528 Wiki: no footer, the header is enough
- TODO: #1527 Wiki: quests page
- TODO: #1530 Content: ten more 0.69d decals (pack decals-069d@2)
- TODO: #1536 Content: the "Alpha" Squad badge costs 10,000,000 silver
- TODO: #1520 New accounts: the Keeper set in preset 2 (AK-12, Saiga-12); premium bonuses +20 % / +50 %
- TODO: #1548 Patch 113: never take the hud's cursor movie off a scene twice (crash at exe+0x14EE8D)
- TODO: #1542 Local launcher: refuse an exe older than the server takes
- TODO: #1549 Lobby: Esc over the results after a match closes them, not the game's menu
- TODO: #1523 Silver only: remove gold from the game
- TODO: #1551 Patch 83: a DXVK fullscreen window DXGI refuses becomes a popup (Vulkan on AMD)
- TODO: #1550 Patch 113: the main menu gives up an awaited key before it closes (a latent crash at exe+0x14EE8D)
- TODO: #1472 fix(updater): report progress while extracting
- TODO: #1539 Nerf the SCAR-H, vz.58 and VSK-94
- TODO: #1517 SV-1367 Dusk: base rarity 0, so it can craft and roll modifications
- TODO: #1502 Keeper of the Artifacts: Onyx rare (48/48/4)
- TODO: #1518 Delta mask and NVD armour 5, NVD sway -10 %, Sniper vest pocket back
- TODO: #1557 Dev shell: share one sccache across worktrees
- TODO: #1519 Give the VKS Vychlop weight -15% instead of aiming speed
- TODO: #1558 Hold every kit to its layout: pockets, pocket size, second weapon
- TODO: #1556 Patch 124: resources helper arena 32 MiB, render arena 320 MiB by default
- TODO: #1560 Artefact tree: Forest Protection and Keeper of the Artifacts go together
- TODO: #1473 fix(client): Linux Calibri from a pinned mirror
- TODO: #1562 Concentration: sway -5% a rank while the painkiller is active
- TODO: #1563 Wiki skills: how many players took each skill
- TODO: #1561 No premium account: its half again is everyone's pay
- TODO: #1565 Skills: seven stock skills and Quick Hands take 3 ranks, each worth more
- TODO: #1540 fix(harness): measure text with the movie's fonts
- TODO: #1566 Wiki skills: plan a build by clicking skills
- TODO: #1569 Patch 128: engine threads get 2 MiB stacks, not 8
- TODO: #1567 Sides: strong players dealt evenly, at the start and on late joins
- TODO: #1564 Patch 126: the game reports its memory headroom to the match server
- TODO: #1570 Refuse a hit effect with a non-zero root-emitter registry index
- TODO: #1571 Token backpack back at level 10
- TODO: #1516 Token backpack: pocket capacity +1 beside its artefact container
- TODO: #1491 Use: Rust detect_usable_object; a usable battery beats a dropped gun
- TODO: #1568 Patch 127: a memory profiler of the engine's arenas (SKHID_MEMORY_PROFILE=on)
- TODO: #1572 Make the 0.21d Radar's electric anomalies hit the legs only
- TODO: #1574 Use scan: deep review follow-ups
- TODO: #1573 Patch 129: the multithreaded arena is at least 1024 MiB
- TODO: #1579 release: the swap check reads the new srp26's whole log

## 7 Nov, 23:16 — TODO: the owner's words (update required)

<!-- Revision 53 (026g-rev53), released 2026-11-07 23:16 UTC. To be worded for players; what it shipped: -->

- TODO: #1510 Patch 109: every kit's artefact slots made the world's at each world load (rev52's start crash)
- TODO: #1509 Cascade: every kind's activation shared (Medic's path); Resonance 9 m, Cascade 6 m

## 7 Nov, 21:40 — TODO: the owner's words (update required)

<!-- Revision 52 (026g-rev52), released 2026-11-07 21:40 UTC. To be worded for players; what it shipped: -->

- TODO: #1505 Release: exe self-test beside step 2, on every core; --no-selftest
- TODO: #1506 Patch 109: fix the crash at a rollback over a Keeper's respawn into another kit

## 7 Nov, 20:47 — TODO: the owner's words (update required)

<!-- Revision 51 (026g-rev51), released 2026-11-07 20:47 UTC. To be worded for players; what it shipped: -->

- TODO: #1351 web-server tests: give the stock account the silver the admin takes
- TODO: #1355 build-content: cache unchanged steps (no change 54 s, lobby change 112 s, was 424 s)
- TODO: #1359 DXVK on Windows: bind the game's dxgi, d3d11 and d3d9 to DXVK's DLLs
- TODO: #1358 release.sh: swap as soon as no match has run for 30 s
- TODO: #1354 Lock vertical sensitivity: Apply keeps an unlock; the greyed slider follows set values
- TODO: #1363 Patch 108: a gun-stock hit kills wherever it lands
- TODO: #1368 Trap 0.55 a foot; the painkiller's pain protection covers it
- TODO: #1369 Take off what a skill opened when the skills change
- TODO: #1372 Patch 113: kits and cursor start over at each match; the main menu covers the hud's cursor
- TODO: #1370 Item search: "+" words for levels, factions and bonuses
- TODO: #1373 Everyone at level 15's last point; new accounts with five skills
- TODO: #1388 release/moderate: watch registrations and sign-ins, ban, mute, close sign-ups
- TODO: #1380 VSSK rifles: Vychlop gets aiming time -10 %, Dusk reload +15 % as their one built-in
- TODO: #1389 Boosters: every built-in bonus shows gold on the card
- TODO: #1390 Lobby: held Alt, medicine cards show Numb Legs, Unflinching, Concentration and Take Cover
- TODO: #1375 Modification window: the item's card is the inventory's, at its size
- TODO: #1376 PPSh-41 Drum: seat the drum in the magazine well (weapons-069@15)
- TODO: #1391 SVU: its iron sights raised, its eye on them (weapons-046@13)
- TODO: #1382 Item search follow-up: Shift+= types +, penalties are no bonus, bonus words by type
- TODO: #1360 Equipment 046@9: four new pieces; the NVD as open goggles; the Sniper set at level 11 and the Veles set at level 13 (the owner's numbers)
- TODO: #1364 Equipment 069@5: the Snow-20 set (the level-11 Sniper's twin) and the Delta mask
- TODO: #1393 Drop one-off checks of shipped changes
- TODO: #1397 One Ruffle runner for the movies' harnesses
- TODO: #1399 Release tests: the early swap's 30 s scale with the test's minute
- TODO: #1400 build-content: read the pierce lines' files only when a list asks for one
- TODO: #1402 Medical skills' texts in the language TSVs
- TODO: #1395 Release: build the server image here, load it on the host
- TODO: #1408 Wiki weapons: choose the round
- TODO: #1412 release/moderate: reset-password, watch, give, money, fuzzy who
- TODO: #1367 Graphics: Vulkan options (frame limit, overlay, low latency, tear-free, dedicated GPU); FOV to Gameplay
- TODO: #1398 Fix the artefact-carry and language-option harnesses
- TODO: #1407 Self-test: fix the four stale exe-patch checks (lohook dispatch, patch 96 exits, artefacts, configs.start chain)
- TODO: #1414 Self-test: derive the pinned checks from the declarations, run it at a release
- TODO: #1415 build-content: packs keyed by the movies they edit, lamps cached, a quick build by default (--full for releases)
- TODO: #1180 [Packet safety v2 1/11] Shared message parsers (inert)
- TODO: #1434 World checks: take the worlds the game writes for a NaN player and a shooter who left
- TODO: #1458 Read uploaded worlds as typed views, every field held to what the game writes
- TODO: #1423 World check cost: a bench over recorded matches, sorted compatibility pairs
- TODO: #1421 Packet safety v2: catch a world check that is wrong before a release, and loudly in a match
- TODO: #1463 check_bench: check with the server's Roster (main does not compile)
- TODO: #1461 Patch 116: srp's ban reasons and the ban's end on the sign-in screen
- TODO: #1466 Notes: what players' games send each other, and how it is checked
- TODO: #1468 match-server: fall back to the games' own check for a kind in doubt (temporary)
- TODO: #1464 Send every kit to the match with its pockets packed (crash of match 0x55809714)
- TODO: #1467 Patch 117: a presenter ignores an event for an effect it holds no entry of (rev50 crash 2026-11-06)
- TODO: #1471 test(srp): fix stale v026g_web assertions
- TODO: #1474 Sell the rank and faction badges in the shop
- TODO: #1469 Patch 117: a character controller's step never leaves its position non-finite
- TODO: #1470 tools/check: world-check and world-drift over a private world corpus
- TODO: #1475 AGENTS.md: the world format and its check
- TODO: #1476 World check: no NaN in a player's speed, last position or a bullet's origin (after patch 117 is live)
- TODO: #1477 Results screen: a map is always usable, bought on click, its item shown again
- TODO: #1478 Renumber controller_position to patch 118
- TODO: #1479 Lobby build: drop RESULT_SHA256
- TODO: #1480 Lobby: the match pop-up over the room window, gone at the next press
- TODO: #1481 simulation_changes: controller position fix is exe patch 118
- TODO: #1486 Rooms: four ready Play waiters open another room (was six)
- TODO: #1485 Read the refusals' clock from GetTickCount, not GetCurrentProcessId
- TODO: #1487 Do not count invalid inputs of a world out of step toward removal
- TODO: #1490 Input safety: 100 invalid inputs in step remove a sender (was 8)
- TODO: #1492 match-server: never relay a refused world; give every waiting game an end
- TODO: #1493 Rooms: say why a match can't take a joiner when it has no world (J;-1;8)
- TODO: #1494 Rooms: J;-1;8 tells the member it joins the next match
- TODO: #1495 Patch 119: a kicked game goes back to the lobby as a lost connection does
- TODO: #1392 Artefact skill tree: the fifth tab, its eleven skills and Forest Protection's glow
- TODO: #1489 Receipts: one per event, none dropped for time
- TODO: #1482 World load receipts: admit on Loaded, answer each refusal once, no receipt timer
- TODO: #1498 simulation_changes: restore the separator before the patch 118 clause
- TODO: #1499 Refused worlds: count only a game's own refusals; end a match with no first world by events
- TODO: #1500 Receipts: number refusals per connection, a waiting slot per kind
- TODO: #1501 Patch 120: a match its game never played closes too (kick/timeout/lost link while loading)

## 5 Nov, 19:51 — TODO: the owner's words (update required)

<!-- Revision 50 (026g-rev50), released 2026-11-05 19:51 UTC. To be worded for players; what it shipped: -->

- TODO: #1308 Lobby: only a buy started in the shop asks about an item owned already
- TODO: #1311 Grenade and trap cards, with Alt after skills
- TODO: #1312 Artifact-master: artefacts recharge 20% faster (built-in bonus 1310)
- TODO: #1268 Medical tree retune: combo skills, fewer ranks, tier-5 either/or
- TODO: #1315 Regeneration booster: regenerates to full health, starts 2 s sooner
- TODO: #1313 Blackout: Tab no longer stops a held Use (artefact search, refill)
- TODO: #1316 Gun-stock hits to the hand kill (patch 108)
- TODO: #1330 Patch 110: keys the desktop moves are moved in the game under Wine's Wayland driver
- TODO: #1283 Test bullet hits at the crossing millisecond, not the 50 ms grid
- TODO: #1323 Opt-in Vulkan renderer (DXVK) for Windows players
- TODO: #1326 Force Protein: gun-stock kills by its carrier send the ragdoll flying (visual)
- TODO: #1338 Ragdoll: no travel cap, a thrown body flies on until friction stops it
- TODO: #1334 Calculator: a wall in front of the target
- TODO: #1339 Login and main menu: closing a message gives the focus back (Esc, close, Enter signs in)
- TODO: #1341 Renderer list: open under its box, and the restart hint
- TODO: #1331 Patch 70 (bake_cache) in Rust
- TODO: #1343 Lobby: held Alt, Bear Arms shows a cancelled movement penalty
- TODO: #1342 Calculator: the formula as numbered steps with this shot's numbers
- TODO: #1347 Rooms: private rooms with bots
- TODO: #1328 Mouse look: "Lock vertical sensitivity": 16:9's look at every window when locked, 1:1 when unlocked (patch 110)
- TODO: #1348 VPN.txt: zapret settings and AmneziaVPN's white-list mode
- TODO: #1349 hud-options harness: Controls part passes again; mouse sliders at their borders
- TODO: #1346 Calculator: the glass wall is just Glass
- TODO: #1340 Weapon card: Pierces, the best round per stat, shotguns by kind
- TODO: #1350 tools/check: run only the checks a change affects, cached by their inputs

## 5 Nov, 09:40 — TODO: the owner's words (update required)

<!-- Revision 49 (026g-rev49), released 2026-11-05 09:40 UTC. To be worded for players; what it shipped: -->

- TODO: #1240 Linux launcher: use Wine's Wayland driver under xwayland-satellite
- TODO: #1243 Blackout: a mode of its own maps; type the configs' modes
- TODO: #1238 Research: never read a departed place's player
- TODO: #1242 Results screen: a NULL map name reads as ""
- TODO: #1231 Lobby: hold Alt to see a medicine's numbers after the medical skills
- TODO: #1245 Patch 95: log the animation pair the registry has no id for (rev47 crash at 0x1F18C8)
- TODO: #1253 Patch 99: a world takes no player input whose rotation no client makes (0.27d's "input is invalid")
- TODO: #1257 Patch 102: a side mouse button is no left click in the menus
- TODO: #1255 Expect starter kit level 7 in the bot-match end-to-end test
- TODO: #1270 srp-recording-to-sur: read the recording's dictionary; keep chosen key frames
- TODO: #1256 Patch 101: a footstep first made by a re-simulation is heard (random step drop-outs)
- TODO: #1258 Patch 100: the sound follows the audio output device (B43)
- TODO: #1247 Patch 96: shots stay audible under heavy fire
- TODO: #1265 Ported guns: other players' shots heard to 200-240 m (pack weapons-reverb-layers@1)
- TODO: #1248 Hash worlds up to 0xF000 bytes; history item sections grow on the heap (patch 98)
- TODO: #1254 Match server: skip a resync whose game already agrees; capture both worlds at a split's first tick
- TODO: #1249 Crash dumps: full memory on SKHID_CRASH_DUMP=full, not a build feature
- TODO: #1260 Crash report: the patch log's tail in crash.txt and the ZIP; the time in UTC
- TODO: #1261 Crash report: the match and the last 1024 notable events (breadcrumbs in the arena's state)
- TODO: #1264 Crash report: what the game was reading when a load crashed (player and stream offset)
- TODO: #1267 Crash dialog: with SKHID_CRASH_DUMP=full, send the report and keep the .dmp; Copy fits one Discord message
- TODO: #1266 Player log tools: the crash ZIPs' text in the collected logs; the crash files' labels on Linux
- TODO: #1259 Server logs: one size-rotated file per server in the data volume
- TODO: #1246 Weapon pickup: every client installs the recipe's gun (rev47 affects_count crash)
- TODO: #1273 Weapon pickup: a player can take its own drop
- TODO: #1275 Animation ids: the cause of the 0x1F18C8 / 0x3B336C crashes (docs)
- TODO: #1286 Ammo cards: bullet speed, range and pellets, in the weapon card's rows
- TODO: #1281 Linux: install the font Calibri into the Wine prefix
- TODO: #1276 An RGD-5 takes two pocket units
- TODO: #1289 Note the one-off RGD-5 pocket reset at release
- TODO: #1290 Grenades: CCD sweeps a sphere inside the capsule, no more falling under the ground (patch 105)
- TODO: #1288 Settings: Names on map (Tab map names without Alt)
- TODO: #1296 Groza: less damage (0.34) and a harder upward kick
- TODO: #1292 Groza: 0.31a2's own aim locator (weapons-031@13)
- TODO: #1293 Collimators: the 9A-91's Cobra dot at the screen's centre
- TODO: #1200 Publish the players' notes of revisions 46, 47 and 48
- TODO: #1155 Preserve battery taker statistics across snapshot loads
- TODO: #1299 Remove the two unlearnable physical skills; Packrat to column 4
- TODO: #1301 Pre-release fixes for revision 49
- TODO: #1295 Wiki: Skills, every skill tree as the lobby draws it
- TODO: #1302 Chat text follows the keyboard layout under Wine (patch 107)

## 4 Nov, 21:29 — Game update 48: no repeated camouflage (update required)

<!-- Revision 48 (026g-rev48), released 2026-11-04 21:29 UTC. -->

Update through the Skhid launcher before playing.

- Match drops and stash maps never give a camouflage or decal you already have.

## 4 Nov, 10:11 — Game update 47: match drops and Team Deathmatch (update required)

<!-- Revision 47 (026g-rev47), released 2026-11-04 10:11 UTC. -->

Update through the Skhid launcher before playing.

- Every match ends with a drop, rolled like a stash map: a weapon, armour, or a camouflage or decal. Never gold, silver or a toolkit, and always in full condition.
- Team Deathmatch: a kill scores three times as much.
- The Blackout notice under the countdown shows its text properly in every language and stays for 10 seconds.

Replays recorded before revision 47 are incompatible with the updated simulation.

## 4 Nov, 08:49 — Game update 46: new-player kits, Vostok spawns and fixes (update required)

<!-- Revision 46 (026g-rev46), released 2026-11-04 08:49 UTC. -->

Update through the Skhid launcher before playing.

**Players**

- Every existing player received 10 stash maps, an AKM, an AKMSU and a Remington 700.
- New accounts start with an AK-74N in the first kit and a Remington 700 in the second, and also own an AKM, an AKMSU and 10 stash maps.

**Maps**

- Vostok (v0.11) uses the v0.26 spawn points: 14 per team in Protective Device and Team Deathmatch.

**Weapons**

- VSS: 20-round magazine, damage at range no lower than 80%, reloads 2.7 s (tactical) and 3.7 s (empty).
- FAMAS: reloads 3 s (tactical) and 4 s (empty).

**Fixes**

- Medic: Larkspur's shared effect now activates reliably for nearby teammates; one booster per pocket.
- Hit markers stay visible when the crosshair is hidden.
- Battery markers update correctly.
- Weapon stats no longer show long decimal tails.
- Fewer resyncs: bullets after a resync load, and repeated clock corrections.

Replays recorded before revision 46 are incompatible with the updated simulation.

## 3 Nov, 20:12 — Game update 45: medical skills, reloads and fixes (update required)

<!-- Revision 45 (026g-rev45), released 2026-11-03 20:12 UTC. -->

Update through the Skhid launcher before playing.

**Medical skill tree**

A third skill tree adds ten skills with original 0.69 icons and translated descriptions. Seven skills have five ranks; three are single-point unlocks, for 38 points in total.

- Potent Painkiller strengthens the painkiller's existing protection by 5% per rank and adds one second of duration per rank.
- Fast Bandaging reduces first-aid kit and bandage activation time by 2% per rank.
- Metabolism starts health regeneration 0.5 seconds sooner per rank.
- Medical Training increases first-aid kit and bandage healing by 5% per rank.
- Adrenalin increases movement speed by 3% per rank while health is below 20.
- Brothers in Arms reduces damage received from allies by 10% per rank.
- Supply Pocket replaces the secondary weapon slot with an additional supply pocket.
- Strong Bones increases maximum arm and leg health by 10% per rank.
- Additional Medicine adds one item to each medicine pocket, within the five-item limit.
- Medic shares Larkspur's active effect with living teammates within 5 metres. Teammate glows last for the full active duration; enemies receive no benefit. "They glow, you shine"

**Equipment, medicine and weapons**

- Supply pockets and artefacts share a maximum of six quick slots. Each supply pocket holds at most five items after bonuses.
- Orange Medikit pain relief corrected to 40%; yellow Science Medkit to 50%.
- SCAR-H uses dedicated 20-round armour-piercing ammunition.
- Corrected tactical and empty reload timings, with matching animations and bot reload waits. Weapon cards show both reload times.

**Presentation and Linux**

- Blackout explains its rules above the pre-match countdown and through a System introduction during each account's first three Blackout matches.
- Corrected weapon icon brightness and the Novice hood neckline.
- Improved modern WoW64 support, automatic Gecko setup, ntsync guidance and XDG settings support. The Linux launcher starts the game without modifying its executable.

Replays recorded before revision 45 are incompatible with the updated simulation.

## 3 Nov, 06:36 — Game update 44: weapon icons and clothing fits (update required)

<!-- Revision 44 (026g-rev44), released 2026-11-03 06:36 UTC. -->

Update through the Skhid launcher before playing.

- New side-profile inventory and shop icons for all 20 recently added weapons, matching the original 0.26 style.
- Corrected the AKMSU magazine position and PPSh-41 Drum magazine orientation in their icons.
- Improved Bandit, Novice and Loner clothing fits around boots and cuffs, fixing pinched trouser legs above the boots.

Weapon statistics are unchanged. Replays recorded from revision 43 remain compatible.

## 2 Nov, 19:46 — Game update 43: new weapons, reloads and fixes (update required)

<!-- Revision 43 (026g-rev43), released 2026-11-02 19:46 UTC. -->

Update through the Skhid launcher before playing.

**20 new weapons**

- OTs-14 Groza, FN SCAR-H, VHS-2 and FN Minimi.
- MP5, SVU-A, L85A2, Fort-401 and Jackhammer.
- CZ 75, MP-443, Beretta 93R, Glock 17 and Colt M1911.
- AKMSU, FAMAS, H&K G3SG/1, Mauser M712, KS-23M and PPSh-41 Drum.
- Includes their ammunition and kill-feed icons. Fort-401 uses a 100-round belt.

**New-weapon balance**

- New primary weapons tuned for distinct roles, with damage, penetration, distance falloff, fire rate, recoil and kick considered against AK-12 and Zubr +8. Pistols remain weaker backup weapons.
- Groza has high penetration: 55 base, 66 with SP-6. L85A2 is available at equipment level 10.

**Existing weapons**

- Separate tactical and empty reloads for AK-74M, AK-74N, AKS-74U, AKMN, RPK, Uzi, AS Val, VSS, AK-12, A-545, ASh-12, 9A-91, VSK-94, PP-2000 and Vityaz, including applicable premium variants.
- PKP gets updated animations and left-hand grip. Kick multiplier reduced from 1.00 to 0.85.
- SOCOM 16 fire rate increases from 300 to 330 RPM.
- Saiga-12 and its premium variant: magazine increases from 5 to 6 rounds; fire rate stays at 350 RPM.
- Saiga-12 and Vepr-12 buckshot: damage multiplier increases from 0.14 to 0.15 (about 7.1% stronger). Slugs are unchanged.

**Fixes and other changes**

- Autobuy can be switched off and back on correctly, and refill-list refreshes preserve its setting.
- Fixed dropped-weapon lifetime and pickup records that could cause resyncs across consecutive matches.
- Fixed a replay crash involving ragdolls and the replay client.
- Fixed stale loadout tooltips after swapping equipment.
- Blackout is always the third room-vote option; its use prompt and progress indicator display correctly.
- Military Medkit takes 2 seconds to activate, followed by a 1-second heal.
- London and Rudnya Team Deathmatch spawn protection is 6 seconds.
- New accounts receive the Novice backpack equipped and antitoxin in place of traps.

Additional collimator/scope fits are deferred from this release.
Replays recorded before revision 43 are incompatible with the updated simulation.

## 28 Oct, 18:37 — Game update 37: matchmaking, Research warnings and map data (update required)

<!-- Revision 37 (026g-rev37), released 2026-10-28 18:37 UTC. Shipped: #691, #692, #463, #694, #695, #696. -->

Update through the Skhid launcher before playing.

- **Matchmaking:** public 8v8 rooms now open on demand, with equipment
  brackets and improved queue transitions. Manually created rooms are
  private. Blackout joins the normal mode pool.
- **Research:** enemy capture and neutralisation attempts now trigger
  pulsing warnings.
- **Kit selection:** a short grace period when the kit screen opens
  prevents a key pressed just before death from accidentally changing
  your kit.
- **Rewards:** farming limits now account for combat activity. Rewards
  against bots are capped at equipment level 7, and eligible finishers
  receive a minimum silver payout.
- **Replays:** solo matches against bots can now be recorded and watched
  from History.
- **Map data:** removed 163.5 MiB of unused vegetation editor data across
  four supported maps and both variants. All 172,493 plant placements
  remain unchanged.


## 18 Oct, 14:43 — Game update 21: weapon balance, magazine on the weapon card, crash reports as ZIPs (update required)

Start `Skhid.bat`: the launcher updates the game (`survarium_skhid.exe`
revision 21, a new `bugtrap.dll`) and downloads the new game content,
`resources.db.patch_21`, one file of 44 MB (43,910,935 bytes, sha256
`0db1c4bcb6f3257d56db8da93e9b918878de39d140ef6eb3bb2e75ce785a0de3`). A game
older than revision 21 can no longer sign in. Replays recorded by games older
than revision 21 can no longer be watched: this update changes what a match
computes, and the game says so when you try.

The values were chosen from the matches played since update 19 (about 10,000
kills by guns): each victim's real armour, the killer's ammunition and the
distance, through the game's own damage rule (damage × (1 − (armour − armour
penetration)), never below 0; both damage and penetration fall to 60 % between
a weapon's two damage distances). The weapon card shows damage and armour
penetration ×100.

- **Armour penetration of the weapons from 0.29, on this game's scale.** They
  came with this game's damage but 0.29's penetration, which is on another
  scale for each calibre (`bullet_pierce`):
  - 5.56 mm, too high: HK416 0.45 → 0.34; M4A1 and MSBS Radon 0.42 → 0.32;
    FN FNC 0.40 → 0.30, and its damage 0.45 → 0.50 so it plays where it played.
  - 4.6 mm and 5.7 mm, too high: MP7, MP7A1, MP7A1 "Legend" 0.55 → 0.30, and
    their damage 0.35 → 0.40; FN P90 0.55 → 0.30.
  - .45 ACP: KRISS Vector 0.45 → 0.25, and its damage 0.45 → 0.42 (its
    players got 1.22 times the kills with it that they got with their other
    weapons).
  - 7.62×54R: PKP "Pecheneg" 0.60 → 0.45.
  - 7.62×39, too low: vz. 58, Valmet, SOK-94 0.30 → 0.40, the AKM's.
  - 9×18, too low: PP-91 "Kedr", AEK-919K 0.10 → 0.20, the Kiparis's.

  Armour penetration also decides what a bullet goes through, so these
  weapons now go through walls as their calibre does.
- **Weapons that won too often** (how many kills a weapon gets against what
  the same players get with their other weapons):
  - SR-2M "Veresk": rate of fire 900 → 800 (`rounds_per_minute`; 1.33 times
    its players' other weapons, the most accurate automatic).
  - SR-3M "Vikhr" and its premium copy: rate of fire 900 → 800, damage
    0.55 → 0.45 (the fastest-killing automatic).
  - AS Val, 9A-91, VSS "Vintorez", VSK-94 and their premium copies: damage
    0.55 → 0.50 (the same 9×39 as the SR-3M).
  - PP-2000: rate of fire 750 → 680 (1.22 times).
  - SVD: magazine 10 → 5 rounds (`magazine_capacity`); damage and rate of fire
    as they were. Its description says 5 rounds in every language.
- **The beginner rifles,** which played weakest (0.54 and 0.66 times their
  players' other weapons): Mosin-Nagant damage 1.0 → 1.1 and armour penetration
  0.35 → 0.40; TOZ-122 damage 1.1 → 1.2.
- **Shop:** the Mosin-Nagant and the PPSh-41 (the starting kit's two weapons,
  which the game prices at 0) are sold at every faction from rank 0 for
  1,000 silver. New accounts still get both.
- **Stamina regeneration bonuses now work.** Every item config and the
  modifications named the bonus `stamina_regenation_speed_modifier`; the game
  reads only `stamina_regeneration_speed_modifier`, so the items' stamina
  regeneration bonuses, the five stamina regeneration modifications and the
  defect did nothing. Renamed in 216 item configs and the 6 modifications.
- **Red-dot and ring sights less bright.** The sights from 0.51 (Aimpoint
  CompM4, Cobra EKP-8, Docter, EOTech 552, Leupold DeltaPoint) glowed 3.3 times
  as bright as in 0.51: their three glowing-dot materials lost 0.51's
  `constant_transparency` 0.3 in the port and had 1. Back to 0.3. The 0.29
  stock sights are as they were.
- **Magazine on the weapon card.** Every weapon's card (83) has a line
  "Magazine" / "Магазин" / "Magazin" / "Magazynek" after the rate of fire,
  with the rounds the weapon's magazine holds, compared like the other lines.
  It is line 134 of the card lines (`gameplay/static_game_parameters.options`,
  `st_inv_magazine_size`), and the lobby movie's card has a ninth row for it
  (`lobby_menu.swf`: sprite 1538 `diff_9`, `ItemCompare`'s constructor).
- **Every changed value's line on the weapon card** shows the new value.
- **Crash reports:**
  - The crash reporter zips the dump itself (`SRP-crash-…-N.zip`, beside the
    game or in the Windows temporary folder; the `.dmp` is kept when zipping
    fails) and puts the newest game, launcher and updater logs of the last
    48 hours in it (`logs/`, with `logs/collection.txt` saying what was taken).
  - Lines of those logs that carry a password, the account digest, a token, a
    key, a cookie or a command line are taken out of the copies in the ZIP
    (the files on disk are not changed). The dump itself is not filtered.
  - The crash window is in the language of Windows (English, Ukrainian,
    Russian, Polish, German) and says where to send the file (#bugreports).

## 16 Oct, 08:27 — Game update 12: Duty exoskeleton, bandit balaclava (update required)

Start `Skhid.bat`: the launcher updates the game and then downloads the new
game content, one file of 86 MB. PLAY turns on once it is in place and
checked. An older game can no longer sign in.

- **New armour: Duty exoskeleton.** Level 15, at Renaissance from rank 10
  (Colonel), 300,000 silver. Body armour 0.87, head 0.72, isolation 0.70,
  weight 35 kg. Takes the usual exoskeleton modifications. It is not found in
  matches.
- **New mask: bandit balaclava.** Level 8, at the Black Market from rank 5,
  10,000 silver. Armour 30, isolation 15, weight 1 kg. It can also drop in
  matches.
- **Starting a match on a slow connection:** a player who loads late now gets
  the other players' entries together with the world. Before, that player
  could go out of step about 3 seconds into the match.
- **Crash reports** now say when an old `shell_32.dll` left in the Windows
  temporary folder caused the crash.
- **Game content now comes as separate downloads.** Later content (items,
  maps) comes the same way: the launcher fetches only what is new. Your
  `resources.db` is put back to the original.

## 15 Oct, 20:02 — Fewer and shorter desyncs, outdated games stopped at sign-in

- **An outdated game is stopped at sign-in** with the game's own "You're
  using an outdated version of the game." message, before it reaches the
  lobby. Start `Skhid.bat`: the launcher updates the game. Games older than
  update 11 are refused.
- **Fewer desyncs:** a player who comes back into a match they left no longer
  goes out of step right after, and a game whose fix did not take is put back
  again at once more reliably.
- **Shorter desyncs:** a player who goes out of step again a little while
  after a fix that worked is put back in about 5 seconds instead of up to 15.

## 15 Oct, 15:39 — Game update 11: FOV setting, exchange both ways, Team Deathmatch end, batteries under the floor (update required)

Start `Skhid.bat` and the launcher updates the game by itself. An older game
can no longer play.

- **Field of view:** a new "FOV:" slider under gamma in Settings → Graphics,
  from 50 to 100 (the game's view was fixed at 65). Iron sights stay close to
  your setting; a full scope looks exactly as before at any setting.
- **Team Deathmatch ends when a team is out.** Before, one dead player could
  stay counted as alive and the match ran on to its time limit.
- **A battery that fell under the floor** can now be picked up: stand right
  above it, look down and press use.
- **Exchange silver and gold both ways in the game:** the gold and silver
  boxes at the top of the lobby open an exchange window. Type how much to pay
  or receive and swap the direction with the arrow button, at 100 silver = 1
  gold. The exchange on the website still works too.
- **Fewer desyncs:** a game that went out of step and did not take the fix is
  put back again, and a move that reaches the server a little late is still
  passed on to the others while their games can take it.
- **Leaving a match:** when a match you left ends, you are no longer sent to
  the next match of the players still in it.
- **Launcher:** Enter presses PLAY.
- **"Matches" window:**
  - Each match shows its level.
  - When JOIN is off, it says why: you are searching, in a squad or in a match, the match has not started, it ends soon, the teams are already even, and so on.
- **Before a maintenance:** in the last 30 minutes, when Play is off, JOIN
  still works for a match that ends before the maintenance. You go onto the
  weaker side at once, even if that makes the sides uneven.
- **Website:** shorter steps on the home page, and a link to the project's
  Discord.

## 14 Oct, 21:26 — Fewer desyncs (update required)

Start `Skhid.bat` and the launcher updates the game by itself. An older game
can no longer play.

- **Back in step faster.** A player who went out of step is put back in one
  go; before, the game often fell out of step again right away, over and over
  for 15 seconds or more. This was the most common cause of lag in the
  evening matches of 14 Oct.
- **Fewer lost moves.** The server packs the other players' moves together
  and sends again what a weak connection lost, so big matches lag less.
- **Respawning into another kit** no longer puts a game out of step. That
  kit's weapons now start on their first fire mode and first ammunition type
  again; nothing you own changes.
- **Joining a running match** works more often: a joiner no longer respawns
  someone in the wrong kit, and one member of a group who is slow or leaves no
  longer keeps the others out.
- **Scoreboard:** a player who joined late now counts right on the Tab
  scoreboard, and the team points show during the countdown.

## 14 Oct, 05:36 — Match recordings

- Matches that had 6 or more players (late arrivals count) are now recorded
  on the server, so that lag and desync problems can be looked into afterwards.
  The recording holds the match's game traffic, not chat and not addresses,
  and stays on the server. A match that never reached 6 players is deleted
  when it ends.

## 14 Oct, 04:50 and 04:52 — "Matches" window with JOIN, login hint

These two come through the launcher: close the game, start `Skhid.bat`, and it
changes the game's lobby and login screens by itself (the original screens are
kept and can be put back).

- **New "Matches" window in the lobby** (a tab after the chat tabs): the matches
  being played right now, with map, mode, how many players each side has, the
  score (batteries or tickets) and how long it has been played. A match that has
  its result is not listed.
- **JOIN button** in that window, one click, no waiting. It is on for you in a
  match only when all of this is true:
  - the match takes players now: it is being played, has more than 2 minutes
    left, and has a free place on a side (a match takes one newcomer at a time,
    so for a few seconds after somebody joins, others see no JOIN on it);
  - you would be put into it at once and it would make the teams **more even by
    value** (gear, level and your hidden rating, yours counted), not just by
    head count: a match whose teams already count alike takes nobody, even at
    3 v 4;
  - you are in the lobby, not searching, not in a match and not in a squad, you
    were never in that match, and your game is up to date.
- When you press JOIN you are put into the match at once, on the side that
  makes the teams more even. The place is held for you for 10 seconds. If the
  match stops taking players before you are in (the teams became even, somebody
  took the place, it is nearly over), the game shows "Error changing readiness
  status" and you are not put in the search.
- **Login screen** no longer shows the original game's registration link; it
  has a short hint on how to get an account here.

## 14 Oct, 03:48 — Game update 8: lag

- After a start, a late join or a resync, a game's clock is behind the match.
  The game used to catch up very slowly, and the server throws away keys that
  come more than a quarter of a second late, so a far-away player's controls
  could do nothing for 6 to 15 seconds. The game now catches up about six
  times faster (a clock 465 ms behind is made up in about 1.6 s), and the
  server measures that lag more exactly.
- Update 8 plays together with update 7, so it is optional.

## 14 Oct, 02:26 — Game update 7: grenades for late arrivals, even teams

- **Players with grenades or traps in a kit can now join a match in progress.**
  Before, such a player was never let in (it failed four times out of four).
- **Teams are made even by value**: each player counts for the gear they can
  play with, their account level and a hidden rating built from how earlier
  matches went. Nobody sees it; it is not the rating in the ranking. With an
  odd number of players the stronger players make the side with one fewer.
  A match with fewer than 4 players moves nobody's hidden rating (such a match
  says little about how teams should be made).

## 14 Oct, 00:44 — Game update 6: three faults when someone joins a match

- A player who joins a running match now appears on the scoreboard and in the
  other lists of players (before, the lists were made once, for the players
  who were there at the start).
- Fixed two crashes of games that were given a newcomer.

## 13 Oct, 23:27 — Game update 5: join running matches, new economy

- **Matches no longer wait for a full lobby.** A match starts with 2 players,
  2 minutes after the second one pressed Play (20 players start at once). It
  takes new players while it is being played, until 2 minutes before its end:
  they go to the side that makes the teams more even. A match holds 20 players,
  10 a side; a place of a player who left is not given again. A late arrival
  is paid at the match's level, which stays what it was at the start.
- **Silver, experience and reputation**:
  - silver of a match is 150 % of the original game's at match levels 0 to 5,
    then 160, 170, 180, 190, 200, 210 and 220 % from level 12;
  - experience of a match is paid twice;
  - reputation of a match and of its quests is 120 %.
  The match's level is the mean of its players' gear levels (the first players
  put into it), so a match that began small is paid at a low level whoever
  joins later.
- **Ammo costs about half the original price** and **needs no reputation rank**
  (in the shop, in the kit's ammo window and in the auto-buy after a match).
  Grenades, traps and drugs keep their ranks.
- **Quest goals count what the in-match quest counter counts**: "Find and bring
  batteries" counts a battery you picked up first (or took from the enemy) and
  put into the container, if no teammate carried it in between; "Steal a battery" counts the one you took and put in; "Win a match
  without losing batteries" can be done only in the battery modes; a kills/
  deaths ratio goal is met at its number.
- **A game whose window is not in front keeps running.** Others no longer see
  you frozen when you alt-tab, and a join is not held up by a game that says
  nothing.
- **Players on bad connections**: the world of a match is now sent in smaller
  steps, aimed at the "free camera, no character" problem in which one player
  loaded the level and never entered. Not yet seen to be fixed.
- Launcher page: a second tab, **"Matches now"**, with the matches being played.

## 13 Oct, 18:38 — Economy, squads off

- **Weapons and armour no longer wear down** in matches (no new defects). All
  worn weapons and armour were mended once.
- **No play-time bonus** to the chance of a drop at the end of a match.
- **Squads are switched off**: an invite is refused with "Squads are switched
  off on this server" and everybody queues alone. Squads were in more than half
  of the matches and kept teams from being made even.
- Launcher page: the numbers (players online, queue, matches, maintenance) now
  refresh by themselves every 10 seconds.

## 13 Oct, 16:27 — Updater

- When the first installation of the game fails, the updater writes what the
  unpacker said into `updater_skhid.log`, so the reason can be found (a player
  had "exit 2" with no explanation).

## 13 Oct, 15:36 — Game update 4: Documents folder

- The game starts when Windows does not let it write to its folder in
  Documents (the cause of two start-up crashes). It then runs with settings
  that are not saved, and a message at the start says which folder and how to
  allow the game in Windows' "Controlled folder access".

## 13 Oct, 12:30 — The launcher installs the game

- A new player no longer needs the original game first: unpack our files into
  an empty folder, start `Skhid.bat`, and the launcher downloads Survarium 0.26g
  (2.9 GB, from Google Drive), checks it and installs it. The unpacker comes
  in our ZIP. Players who have the game already are not affected.
- **Game update 3 (download of 12:22):** the last battery could not be put into
  its container once a team had nine, which ended the match only on the time
  limit and stopped stealing. The containers stay usable now. (Since then a battery match
  has ended by its rule and not on the time limit: 13 Oct, 19:01.)

## 13 Oct, 10:30 — Launcher page

- The launcher's page has the game's original look again, and a link to Discord.

## 13 Oct, 09:48 (server) and 09:50 (download) — The launcher works again

- The game's own launcher starts again with our files: its page is ours (top 10,
  players online, queue, matches, accounts), it no longer asks any Vostok Games
  address, and it **updates your Skhid files by itself** from the download on
  the site each time it starts, including its own updater.
- A search for a match **restarts when your equipment level changes**.
- Quests that need grenades or artefacts are offered only once the store that
  sells them is unlocked.
- Fixed a crash after sign-in: a game that had not loaded any match was sent a
  results screen.

## 12 Oct, 22:18 — Search chat lines

- A line in the general chat when somebody starts or stops searching, and
  when a match starts, with whom. Everybody listening to the general chat sees
  it; the join line is shown once per 30 seconds per player.

## 12 Oct, 21:10 and 21:20 — New download

- The download opens the server `skhid.link` by itself (no address to type).
- Our own **crash report window** in the style of the original; "Submit bug"
  opens our Discord.
- The Linux (Wine) launcher is in the ZIP. The launchers and texts are English
  by default (21:20).

## 12 Oct, 19:16 — Leaving a match, camouflage

- **Leaving a match from the menu really leaves it.** Before, Play sent you
  straight back to the same match (a 1 v 1 reopened over and over). A game that
  crashed or lost its link still gets its place kept.
- Moving a camouflage between kits refreshes the kit.

## 12 Oct, 18:43 — New download

- The game says which version of our patches it has when it signs in, so the
  server knows who has updated.

## 12 Oct, 14:38 — Crash of every game in a match

- A match no longer crashes every game at one moment: a respawn with a kit that
  had no weapon (empty second kits and the premium kit of every premium
  account could be chosen in a match). Such kits can no longer be chosen.
- A match whose games have all stopped now ends once a player has waited about
  20 seconds for the world, instead of holding its players for 9 minutes (it
  had sent them back to the dead match each time they pressed Play).

## 12 Oct, 13:32 — Update

- The results screen you have not seen yet is kept across a server restart.
- A player who comes back into a Team Deathmatch in progress no longer gets
  wrong ticket counts.
- A game that is still connecting is waited for (3 seconds) instead of being
  told to disconnect when its first packet is lost.
- Impossible mouse turns sent by one game are no longer passed to the others
  (one bad input used to crash every game).

---

## Good to know

- The in-match quest window and the "Mission accomplished" card use the game's
  own numbers, so they do not show the 120 % reputation; the results screen,
  reputation bar and rank do.
- The kit's ammo window shows the original price for ammo you own; the shop
  price is the one the server uses.

## 17 Oct, 12:30 — TODO: the owner's words (update required)

<!-- Revision 17 (026g-rev17), released 2026-10-17 12:30 UTC. To be worded for players; what it shipped: -->

- TODO: #143 AGENTS.md: releases set the revision and tag; where the game's symbols are
- TODO: #141 release.sh: the go first, the maintenance at once, the build during the countdown; --now
- TODO: #142 0.26g: every map from the game data, nothing by level
- TODO: #144 Launcher without SHOP, site without the silver and gold exchange
- TODO: #145 release.sh: each release sets its revision (live + 1) and records and tags itself
- TODO: #148 The third kit for every account, premium or not
- TODO: #149 One cosmetic worn by many items (exe patch 30: taking it off names the item)
- TODO: #151 Replays of older games: refused, said why; a release raises the oldest replayable revision
- TODO: #150 Patch 31: a kit chosen before the match starts is played at once
- TODO: #152 Patch 31: the switch looks only at the match's places and always gives the new kit its protection

## 17 Oct, 15:38 — TODO: the owner's words (update required)

<!-- Revision 18 (026g-rev18), released 2026-10-17 15:38 UTC. To be worded for players; what it shipped: -->

- TODO: #157 Revision 17's SVD: 10 damage points less, checked on the candidate data
- TODO: #156 026g client patch 33: the archive reads' order is a strict weak ordering
- TODO: #160 026g client patch 35: a baked camouflage texture missing from the baker's list is baked again instead of stopping the game
- TODO: #161 patches.tsv: patch_17's Google Drive mirror
- TODO: #163 Shop: the factions' camouflages, the Vityaz and the Lancaster are sold
- TODO: #162 Client patch 36: the memory arena "ai" is 4 MiB instead of 256 KiB

## 17 Oct, 18:12 — TODO: the owner's words (update required)

<!-- Revision 19 (026g-rev19), released 2026-10-17 18:12 UTC. To be worded for players; what it shipped: -->

- TODO: #168 Release of weapon scopes and the 0.29a3 weapons: #153 + #155 + #159 on main

## 18 Oct, 02:10 — TODO: the owner's words (update required)

<!-- Revision 20 (026g-rev20), released 2026-10-18 02:10 UTC. To be worded for players; what it shipped: -->

- TODO: #171 Squads of two: SRP_SQUAD_SIZE, an invite into a full squad is refused
- TODO: #172 Revert "Squads of two" (#171)
- TODO: #175 0.26g matches: 8 a side by default, not 10

## 18 Oct, 21:55 — TODO: the owner's words (update required)

<!-- Revision 22 (026g-rev22), released 2026-10-18 21:55 UTC. To be worded for players; what it shipped: -->

- TODO: #184 Changelog: game update 21
- TODO: #185 Shop: stop selling the Russian and Belarusian flags and coats of arms, the USSR flag and the red star
- TODO: #187 Admin page: reset a forgotten password while srp runs
- TODO: #186 Site: damage calculator tab (/damage), English and Ukrainian
- TODO: #189 Password reset: close the sign-in race, write only the account, report errors

## 19 Oct, 10:52 — TODO: the owner's words (update required)

<!-- Revision 23 (026g-rev23), released 2026-10-19 10:52 UTC. To be worded for players; what it shipped: -->

- TODO: #191 Site in the calculator's look; calculator: healing table, play-area map, aligned bonuses
- TODO: #192 Damage calculator: armour picker by icon and level, item protection by its bonuses
- TODO: #193 Website: Maps tab (spawns, batteries, chargers, containers, artefacts)
- TODO: #194 Reroll offers three on items of few types; backpacks may roll health regeneration
- TODO: #188 Patch 31: before the start a drag turns the camera and the wheel moves it, as in the lobby
- TODO: #180 Match native game memory defaults to launcher budgets
- TODO: #178 Fix launcher crash when an install starts with stale status information
- TODO: #196 Shop: sell the STK2 Novice's knit cap to everyone
- TODO: #197 Site: Maps tab and calculator built with revision 23's patch

## 19 Oct, 18:03 — TODO: the owner's words (update required)

<!-- Revision 24 (026g-rev24), released 2026-10-19 18:03 UTC. To be worded for players; what it shipped: -->

- TODO: #204 Patch list: Google Drive mirrors of patches 19 to 23
- TODO: #202 No tutorial: new accounts start with 10k silver, 500 gold, the Scavengers and ammo
- TODO: #203 Rooms: every PvP match is a room's (the in-game Rooms window); the old queue goes
- TODO: #206 Patch 39: the Tab list shows the places in the match, none whose player left
- TODO: #207 Site: Maps tab and calculator built with revision 24's patch

## 20 Oct, 08:36 — TODO: the owner's words (update required)

<!-- Revision 25 (026g-rev25), released 2026-10-20 08:36 UTC. To be worded for players; what it shipped: -->

- TODO: #213 Lobby: every Get Gold opens the exchange, not the online store
- TODO: #214 Exchange: a typed amount over the balance becomes the most it pays for
- TODO: #215 Lobby: Buy on an owned item: modified ones too, no "already purchased" question
- TODO: #216 Lobby: craft window: right-click Buy and Sell; Continue and Exit after an upgrade
- TODO: #217 Lobby: Optics in a weapon's right-click menu (opens the scope editor)
- TODO: #201 Patch 38: spotting has no cooldown, and a battery's body spots it (simulation change)
- TODO: #200 Fall damage as in 0.27: fatal_damage 1.0 (simulation change)
- TODO: #205 Patch 40: a model's LOD and screen factor at a wider field of view are the original's
- TODO: #212 Rooms: the map vote runs until the match starts
- TODO: #218 Lobby movie: one driver builds every lobby change, in order
- TODO: #219 Rooms: the room's window under a match's results
- TODO: #210 Late joiners: fewer players first, then the side they played on, then the balance
- TODO: #211 Rooms: a member sees it is in a room (yellow tab, red Leave room)
- TODO: #222 Ukrainian: the Duty faction is Долг
- TODO: #209 Late joins: a failed joiner closes nothing, and no joiner waits for a game that is not playing
- TODO: #221 Battery pick-up 20 % faster (take_time 0.6 -> 0.5)
- TODO: #199 Release: rebuild the Maps tab and the calculator from the release's patches
- TODO: #224 re-kit 0.26g: weapon draw/holster, the modifier getter, the battery's states

## 20 Oct, 20:38 — TODO: the owner's words (update required)

<!-- Revision 26 (026g-rev26), released 2026-10-20 20:38 UTC. To be worded for players; what it shipped: -->

- TODO: #228 Clippy clean, and clippy in the dev process (AGENTS.md)
- TODO: #229 Rooms: the create window remembers the last room made by hand
- TODO: #236 Patch 43: the player's own row in the Tab list is gold
- TODO: #232 Rankings: right-click a player to see their equipment
- TODO: #233 Rooms list: the selected room's players below State; right-click for their equipment
- TODO: #234 Rooms: a match starts at the room's minimum, or is called off
- TODO: #237 selftest: the relocation-under-site checks include one starting 3 bytes before
- TODO: #240 Admin page: take silver, gold and items from an account, with a preview
- TODO: #243 Drop cards: one per player of a match, own matches only; log sales and exchanges
- TODO: #242 Weapon balance 2: AK-12 50 / 35 (premium: silver only), Socom16 damage 60
- TODO: #239 Battery events pay per match at most as many times as the map has batteries (anti-farming)
- TODO: #245 Rooms with a PIN: their matches pay no rewards

## 21 Oct, 13:10 — TODO: the owner's words (update required)

<!-- Revision 27 (026g-rev27), released 2026-10-21 13:10 UTC. To be worded for players; what it shipped: -->

- TODO: #248 Flash movies as committed ActionScript source (baseline: all eight trees rebuild exactly)
- TODO: #253 Rooms: room chat and Join room from a friend's menu (source tree)
- TODO: #247 Fall damage: how speed counts
- TODO: #254 Rooms: who came by Play leaves its room after the match it played (without squads)
- TODO: #255 Rooms: a restarted game learns its room before the room plays with it (source tree)
- TODO: #256 Replay tests: fixtures of today's revision, not 11-15
- TODO: #257 Rooms: Switch room as the game's normal button, with why to switch
- TODO: #259 Client programs: ordinary Windows binaries (std, static MSVC CRT, version info, icon)
- TODO: #258 Updater: PLAY only for a game the server lets in; release puts the ZIP in before srp starts
- TODO: #260 Weapon balance 2, retuned: AK-12 piercing 40, Socom16 damage 70
- TODO: #264 HUD at 4K: hit marks and crosshair centred at any UI scale
- TODO: #265 Weapon balance 2: the A-545 takes 0.28a's nerf
- TODO: #266 Grenade bounces louder: impact sound settings (content-edit grenade-bounce-1)
- TODO: #261 Results screen: drop card slot greys once used or refused; messages show over the screen
- TODO: #262 Lobby source: names for every placeholder, named numbers in every movie
- TODO: #263 Golden weapons: only the silver bonus, as the weapon's own modification; upgradable as the plain weapon
- TODO: #267 release/build-content: the next content patch from a manifest of what should be live
- TODO: #268 Reroll: keep the old modification (the price stays paid)
- TODO: #269 Ported masks: the Army balaclava (1823) and five 0.69d masks, one content patch
- TODO: #270 Patch 46: on the death screen a drag turns the camera; the wheel does nothing
- TODO: #271 Death poses 1: remove the face-down death pose that looks into the arms
- TODO: #272 Crouched steps audible at 40 % of walking
- TODO: #273 Weapon camo, the workbench, decals and instant preview (#244) on main for revision 27
- TODO: #274 Grenade bounce retuned: only the distance preset changes (mid_range)

## 22 Oct, 14:12 — TODO: the owner's words (update required)

<!-- Revision 28 (026g-rev28), released 2026-10-22 14:12 UTC. To be worded for players; what it shipped: -->

- TODO: #276 Rooms: the results stay open when Play's member leaves the room after a match
- TODO: #277 One pocket an item type (server rule, kit migration, lobby drop targets, 4th-grenade fix)
- TODO: #278 Battery modes: respawn 10 s
- TODO: #279 UI at 4K: Esc menu, Settings, cursor, replay controls and lobby pop-ups take the 1080p scale
- TODO: #281 v0.11 maps: spawn protection 6 s
- TODO: #280 Patch 49: the game stops at its start without a patch its release requires
- TODO: #283 Lobby: item search (always open, typing starts it, levels and kinds) and lobby keys (R, Enter, Esc)
- TODO: #290 Golden weapons: the shop and bundles show the silver bonus again
- TODO: #292 Rerolls: no wait between silver ones; no Upgrade at three modifications
- TODO: #291 Lobby: best bonus in gold, and the bonus range in the reroll window
- TODO: #284 Release overlay test: expect required_patches (after #280)
- TODO: #287 Content: 38 decals and the Steam camouflage from 0.69d
- TODO: #293 Premium armour: its bonuses rerollable modifications of its own, upgradable as the plain piece
- TODO: #294 Crafts: a golden item is a donor for its plain one too
- TODO: #295 Lobby: compare with the item being upgraded; premium bonuses in gold
- TODO: #296 Patch 52: a key in the lobby no longer kills the game when the focus is on a dead object
- TODO: #298 Lobby: craft list and compare colours; sight card's kit weapons in gold; character menu in the shop
- TODO: #299 Shop: Attachment on a kit item no longer crashes; its window lists the inventory
- TODO: #300 Rooms: browse All rooms from a room (My room / All rooms tabs)
- TODO: #301 Lobby: no New Year tree, gifts or Christmas sound; two bulbs light the workbench
- TODO: #302 Lobby: the camera turns again after the upgrade window closes

## 22 Oct, 14:57 — TODO: the owner's words (update required)

<!-- Revision 29 (026g-rev29), released 2026-10-22 14:57 UTC. To be worded for players; what it shipped: -->

- TODO: #304 Pockets: equipping a medkit, grenade or trap works again (rev 28 regression)

## 23 Oct, 04:36 — TODO: the owner's words (update required)

<!-- Revision 30 (026g-rev30), released 2026-10-23 04:36 UTC. To be worded for players; what it shipped: -->

- TODO: #297 Research (mode 5) as 0.27d shipped it: exe patch 53, 25 maps, hud, lobby, srp (for the release after revision 28)
- TODO: #307 Generic tooling: .srpx arena, call-shape models, content value-type check
- TODO: #310 Research: review fixes (slot 7 argument order, scoreboard, draw at the goal) and slots driven through the game's caller
- TODO: #309 Any modification of an item may be rerolled
- TODO: #306 Ban texts: no prohibited-software header, a neutral fallback reason
- TODO: #312 Lobby: the Attachments window opens again after it was closed once (rev 28 regression)
- TODO: #313 Patch 48: an upgrade window closed at once leaves the kit's weapon in the hands
- TODO: #308 Artefacts buffed: Spring's aim time and no slow, Lifebone's full heal, one press for every artefact of a kind (patch 54)
- TODO: #317 Engine-function library: plain cdecl calls into LTO-ABI engine functions, checked against the re-kit rows
- TODO: #320 Exe patches: link the arena (.srpx) from C/NASM sources, no pinned addresses
- TODO: #314 Kit presets: five kit sets, the active one is the kits, a Character dropdown, and a preset offer on room join
- TODO: #321 Lobby: Play and the rooms' entries greyed until the reasons are known; a refused Play closes the rooms window
- TODO: #324 Shop shows only the bundles: reputations again after the price list
- TODO: #322 Reliability never rolls: upgrades, rerolls and drops leave it out
- TODO: #323 Updater: a file Windows Security blocks stops the update, never "up to date"
- TODO: #325 Artefact hints say the new numbers (Spring, Lifebone, Onyx)
- TODO: #326 Reroll window: remove the one-modification lock code left after #309
- TODO: #327 Upgrade: a failed craft no longer takes a modification away
- TODO: #328 Reroll window: the game's own Cancel in place of "Keep old"
- TODO: #329 Craft window: Buy from its slots; the TT-33 in the shop at 500
- TODO: #315 Patch 45: the camera flies to the bench at once
- TODO: #330 Research HUD: "Capturing unit..." on one line, not "Captu"

## 23 Oct, 13:10 — TODO: the owner's words (update required)

<!-- Revision 31 (026g-rev31), released 2026-10-23 13:10 UTC. To be worded for players; what it shipped: -->

- TODO: #334 Modification window: hovering the item shows its stats tip
- TODO: #332 Shop: a kit item's menu acts on that item (Modification refused on rev 30)
- TODO: #336 T16: Regeneration modification works, it is just small (findings + re-kit rows)
- TODO: #333 Research HUD: units under the timer from the first frame, below the respawn line
- TODO: #339 Crouched steps fire: the moving crouch clips get the step event channel (T27)
- TODO: #340 Larkspur (Lifebone): active cooldown 15 s -> 45 s
- TODO: #338 Lobby: Autorepair box gone, Autobuy on by default, larger loadout switcher, inventory loadout badges
- TODO: #337 Protective mask (1816) is just a mask: worn with a helmet (T28)
- TODO: #341 Master set: its camouflage net drawn as a normal alpha-tested material, not a glass-like forward one (T31)
- TODO: #225 Patch 42: dynamic anomalies as the release had them, on London and Cologne (exe, data, bots)
- TODO: #342 Match HUD: keys 1/2/3 pick a kit and Hide chat in match (patch 58, T29)
- TODO: #345 Take the dynamic anomalies (#225, patch 42) out of revision 31
- TODO: #349 Lobby: Esc closes the topmost modal only, from one modal stack
- TODO: #350 Esc follow-up to #349: box over results, invite Esc hides, craft search, loading, dropdown order
- TODO: #352 Research: count captures in the player's own kit cell
- TODO: #353 Research HUD: units back at rev 30's height

## 25 Oct, 12:14 — TODO: the owner's words (update required)

<!-- Revision 32 (026g-rev32), released 2026-10-25 12:14 UTC. To be worded for players; what it shipped: -->

- TODO: #356 Upgrade window: loadout badges on the item and donor slots
- TODO: #368 Patch 62: F11 hides the whole interface (match and lobby); no-UI battery mode spec
- TODO: #397 Bandages: hands and legs full, pain, body and head 35 %
- TODO: #400 New accounts start with a starter kit
- TODO: #408 Onyx nerf: -60 % for 3 s, +1 s for each other Onyx
- TODO: #414 Artefacts: the carrier sees his own glow in first person
- TODO: #423 Onyx: -75 % when active
- TODO: #422 Rooms: the create window opens with its saved settings, preloaded
- TODO: #424 Lobby card: stats over their scale show their real value
- TODO: #418 Kill feed: wall, ricochet and pain-shock icons after the weapon (patch 67)

## 25 Oct, 13:52 — TODO: the owner's words (update required)

<!-- Revision 33 (026g-rev33), released 2026-10-25 13:52 UTC. To be worded for players; what it shipped: -->

- TODO: #436 Kill feed: a suicide row with the pain icon no longer empties the feed

## 25 Oct, 18:43 — TODO: the owner's words (update required)

<!-- Revision 34 (026g-rev34), released 2026-10-25 18:43 UTC. To be worded for players; what it shipped: -->

- TODO: #443 SOCOM 16 nerf: damage 70 -> 60, armour piercing 45 -> 40, equipment level 15
- TODO: #444 Patch 72: falls gain speed for the time they fell, not per step of a split tick
- TODO: #367 Research: capture timers and the units' markers on the screen
- TODO: #450 Reroll: every modification change costs the same
- TODO: #440 Patch 70: baked camouflage textures kept across games, made once, held for the game
- TODO: #453 Network help: clearer "no connection" errors in every language, VPN.txt, firewall script
- TODO: #456 SVD at equipment level 15
- TODO: #457 AGENTS.md: types and states (illegal states unrepresentable, parse don't validate)
- TODO: #458 Revert Research HUD markers (#367) for rev 34

## 26 Oct, 15:08 — Game update 35: Blackout, London spawns and ragdolls (update required)

<!-- Revision 35 (026g-rev35), released 2026-10-26 15:08 UTC. To be worded for players; what it shipped: -->

Close the game and start `Skhid.bat`. The launcher installs revision 35 and
its new game content. Older game versions can no longer sign in.
Recordings made before revision 35 can no longer be watched, because this
update changes what a match computes.

- **Blackout — a new Protective device mode.** Collect batteries with the
  usual rules, but with the normal interface hidden: no crosshair, minimap,
  health or ammunition display, score, kill feed or objective markers.
  Hold **Tab** to check ammunition, quick-use items, player markers, match
  time and chat history. Looking around still works while checking, but
  movement and other actions pause; release Tab, then press an action again
  to use it. When dead, Tab also shows your kits, and **1–3** still selects
  a kit. Chat appears while typing. Blackout awards **double match points,
  silver, experience and reputation**; PIN rooms still give no rewards.
  It is available in the normal room mode pool, and room creators can
  deselect it.
- **London:** removed the anomalies and moved both teams' spawn points
  inside their buildings, onto the first floor above ground level. Each
  side has ten spawn positions, used consistently in Protective device,
  Protective device with chargers, Team deathmatch and Research.
- **Ragdolls:** bodies now collapse in response to the killing hit, carry
  their running momentum and settle against the ground and stairs. Dropped
  weapons fall beside them, and further shots can move a body again. The
  death camera follows your body's head while still letting you look
  around. Bodies do not block bullets or battery pickup.
- **Private rooms:** the creator starts the match with **Start** and uses
  the **« / »** buttons to arrange both teams. You can start alone at
  **1 v 0**, practise with uneven teams such as **1 v 10**, or fill all
  twenty places, with up to ten players per side. The game keeps the
  chosen teams between matches and waits for the creator to start again.
- **Death effect:** the view gradually dims, loses colour and narrows
  around the edges during the respawn countdown. Its pace follows the
  time left, the scene remains visible, and the view clears on respawn.
  Kit selection and the rest of the interface stay readable above it.
- **Weapon icons:** weapons added from later versions now show their own
  kill-feed icons, including the HK416, P90, MP7, Saiga-12K and Pecheneg.
  The M4A1 also uses the correct M4 icon.
- **Minimap:** choosing Hidden now keeps it hidden after restarting the
  game or loading another match. Changing its position takes effect
  immediately.
- **Crash reports:** the crash window now shows useful details even when
  Windows cannot save a memory dump, with a **Copy** button for reporting
  them. Reports also retain game logs containing Cyrillic, Polish or
  other supported local characters instead of discarding those logs.

## 27 Oct, 21:18 — TODO: the owner's words (update required)

<!-- Revision 36 (026g-rev36), released 2026-10-27 21:18 UTC. To be worded for players; what it shipped: -->

- TODO: #556 Changelog: revision 35 for players
- TODO: #558 release: ship and check the bots' data files (maps, routes table) with the release
- TODO: #566 release: the bots' foliage file in the bot data list
- TODO: #578 Bots at every equipment level, in the top players' kits
- TODO: #569 Rooms: a private room has no max level
- TODO: #599 Firewall script: in Russian, and it asks for administrator rights itself
- TODO: #686 Fix Research markers and countdown layout using Rust
- TODO: #689 Medicines: accurate card values, activation sweep and effect countdown in the quick slots, gray while pending

## 29 Oct, 20:32 — TODO: the owner's words (update required)

<!-- Revision 38 (026g-rev38), released 2026-10-29 20:32 UTC. To be worded for players; what it shipped: -->

- TODO: #698 Changelog: revision 37 for players, including rewards and solo replays
- TODO: #727 Add weapons wiki, recoil comparison and detailed game tooltips
- TODO: #739 Shop: buy an item by dropping it on its slot
- TODO: #721 Game languages: ten dictionaries as TSVs, Belarusian, Czech/Hungarian/Finnish/Serbian, Language in Settings
- TODO: #741 Rust patches: typed raw handles, layout only in raw
- TODO: #745 Weapon rolls: recoil and aim time take effect; chamber time on the card
- TODO: #716 Flag of Serbia decal: red over blue over white
- TODO: #746 Site: the wiki takes the calculator and the maps, and gets a modifiers page
- TODO: #750 Equipment through 0.29: 84 pieces, balanced against native gear
- TODO: #752 Weapons wiki: shots at their own moments, views hold at their last shot, no Next shot
- TODO: #699 Detach selected helmets on fatal headshots
- TODO: #754 Equipment: its texts in all ten languages (release 38 content build)
- TODO: #753 Weapons wiki: sideways kick at a degree a unit; smooth camera shake
- TODO: #757 Wiki: Equipment, every armour piece with its protection, weight and bonuses
- TODO: #755 Notes: what the 0.26g armour parameters do
- TODO: #756 Headwear: the 0.29 helmets fly off on fatal headshots; the knit cap doesn't
- TODO: #758 Wiki modifiers: Can roll leaves out what an item comes with
- TODO: #760 Exoskeleton boots and gloves without their black areas (pack exo-gear@1)
- TODO: #763 Exo boots' lobby icons at the stock boots' angle (exo-gear@2)
- TODO: #762 Release: per-release item tables (equipment, weapons) in the record
- TODO: #761 Wiki equipment: flying off only in the card's details
- TODO: #759 Built-in bonuses at the second-strongest strength; exoskeleton suits buffed
- TODO: #751 Carry and share artefacts with animated hand poses and death drops
- TODO: #765 Match: an anomaly artefact pickup scores 15 (5 with full containers)
- TODO: #770 Equipment 0.29: no donor placeholder descriptions
- TODO: #771 Equipment 0.29: German placeholder descriptions too
- TODO: #773 Weapon card: chambering time shows only the new value
- TODO: #774 Exoskeleton gloves keep their stock icons (exo-gear@3)
- TODO: #775 Equipment 0.29: no shader 0.26g lacks (Watchman gloves crash)
- TODO: #777 Artefact carry: H held, then a quick key, raises the artefact
- TODO: #779 Artefact carry: H's up comes from the key handler (stuck carry key)

## 30 Oct, 17:44 — TODO: the owner's words (update required)

<!-- Revision 39 (026g-rev39), released 2026-10-30 17:44 UTC. To be worded for players; what it shipped: -->

- TODO: #804 caddy26: plain TCP only (net.mptcp.enabled=0)
- TODO: #787 Launcher: the language is the game's, every language, kept in user.cfg
- TODO: #783 Artefact carry: H's key states as the engine defines them
- TODO: #790 Artefact carry: no gun falls from a carrier's death
- TODO: #792 Late join: a loaded world puts its alive players into it (patch 82)
- TODO: #806 Equipment from 0.31a2 and 0.46c2: 35 of the owner's 38 picks (pack equipment-046@4)
- TODO: #825 Backpacks from 0.69: the Medic's bag and the Soldier's backpack (pack equipment-069@1), into main
- TODO: #793 Rooms: the chosen room's card keeps one layout through the vote
- TODO: #786 Release: build and stage before the go, then the maintenance and a quick swap
- TODO: #789 Lobby: the kit's movement speed beside the weight
- TODO: #828 Release: close four gaps found in releases 36-38
- TODO: #831 Minimap: a late joiner's allies get the ally's icon
- TODO: #832 Revert #792: the world load already inserts its players (patch 82 never acts)
- TODO: #829 Hud: the Double cylinder's quick-slot icon
- TODO: #834 Wear the exoskeleton boots under full-length trousers
- TODO: #781 Artefact carry: the held hand breathes and flexes its fingers
- TODO: #835 Ragdoll: no headshot launch (exp_neg is 0 from 20)
- TODO: #764 Add breakable map lamps with the Rust patch framework
- TODO: #838 Wiki icons: read the shop filters from FiltersWindow's list functions

## 31 Oct, 19:04 — TODO: the owner's words (update required)

<!-- Revision 40 (026g-rev40), released 2026-10-31 19:04 UTC. To be worded for players; what it shipped: -->

- TODO: #842 Shop filters: one table the lobby build and the wiki read
- TODO: #843 Lamps: orient each shatter burst in a frame the game can build
- TODO: #841 Rooms: drop the vote sentence from the room's bar
- TODO: #845 Lobby: a right-click menu's Buy buys the item it was opened on
- TODO: #852 Play that would queue offers the other bracket's room as Join does
- TODO: #857 Tab map: names over the player icons while Alt is held (patch 82)
- TODO: #860 Tab list: Ctrl shows a cursor, and a row's menu sends a friend request (patch 86)
- TODO: #876 Rooms: members by Play stay after the match; the results stay up under room changes
- TODO: #863 Settings: Hide hit markers, Hide player scores (exe patch 83)
- TODO: #862 Lobby: transient windows (History closes when anything else opens; PvP/bots list over Rooms)
- TODO: #879 Settings HUD group: "Hidden minimap" as "Hidden crosshair"
- TODO: #878 Mute chat: two state-dependent entries in the lobby's player menu and the Tab list's row menu (patch 86)
- TODO: #880 World frame check: the match server and the game refuse a world no game could load (patch 87, crate world-frame)
- TODO: #895 Short scope slot label and stock scope names that fit the upgrade window
- TODO: #884 Squads of two: Play and Join take the mate along, marked in the rooms
- TODO: #881 Music: the menus' and maps' themes, 15 s past the start (patch 88, pack music@1)
- TODO: #851 STK2 outfits: the bandit's, the Novice's and the loner's pieces (packs stk2-bandit, stk2-novice, stk2-loner)
- TODO: #883 Patch 84: a bullet that hits a player stops the healing drug in use
- TODO: #901 Blackout: show teammates' markers all match, not only on Tab
- TODO: #882 Medicines: three coloured medkits, all five made from one table
- TODO: #805 Rudnya (v0.69): 0.69d's Rudnya as map 204 and its battery and Research modes (216-218)
- TODO: #909 Launcher: read the installer's values without opening any key
- TODO: #778 Lobby scene picked in a lobby window, the squad commander's in a squad, shown at once behind a fade (patch 81); patch 45 round 7
- TODO: #776 Content: the 0.46c2 hangar and 0.69d tent-camp lobbies (lobby-hangar-046@7, lobby-camp-069@9)
- TODO: #802 STK2 bomb shelter lobby (lobby-stk2-bunker@4): relit warm, the whole shelter; the Bar dropped
- TODO: #915 Lobby selection review: keep the lobby under the upgrade window, drop content-rev40
- TODO: #899 Start Skhid without the updater; split the Defender exclusion from the network setup
- TODO: #913 Lobby button: drawn at its box's size (it vanished in the game)
- TODO: #919 Rudnya (v0.69): ammo only at the bases
- TODO: #916 Lobby packs: textures 0.26g already has drawn from its own files (hangar @9, camp @17)
- TODO: #920 Drops: no camouflage or decal the player already has

## 1 Nov, 22:38 — TODO: the owner's words (update required)

<!-- Revision 41 (026g-rev41), released 2026-11-01 22:38 UTC. To be worded for players; what it shipped: -->

- TODO: #921 Remove dead Rust code
- TODO: #922 Remove stale docs, unused 0.100b tools and unused example files
- TODO: #923 Remove the dead tutorial code from the lobby and hud movies
- TODO: #924 Small audit fixes: Blackout in Matches, one on/off switch, one mask length, RUST_PATCHES
- TODO: #926 Remove old notes and one-off audits
- TODO: #946 Rudnya (v0.69): each base ammo crate refills its own team only
- TODO: #991 Notes: the 0.26g renderer as a light bake needs it
- TODO: #999 Login: ask for the nickname, not the e-mail
- TODO: #983 Shop: a check mark on owned items, and a Hide owned box
- TODO: #985 Rooms: rejoin the room's running match through the room after a relaunch
- TODO: #982 Queue of a full room offers a loadout as Join does
- TODO: #1000 Batteries: points for a battery's new progress toward its container (patch 92)
- TODO: #984 Lobby: buying an item owned asks first; only the inventory's right-click Buy skips it
- TODO: #1002 Player vs Bots: drops roll at match level 7 at most, drop cards too
- TODO: #893 Weapon kit, step A: the kit transport and a second decal on weapons (patch 68, Rust)
- TODO: #996 Patch 91: a weapon shown while aimed keeps its body
- TODO: #1004 Upgrade window: a double click puts a camouflage, decal or scope in its slot
- TODO: #1003 Shop: a consumable's buy starts at 30
- TODO: #1009 Download mirrors: the game's archive and the patches from many addresses, resumed, logged
- TODO: #990 build-content: files an earlier version of a pack left stay, listed
- TODO: #1013 Setup scripts: English as well as Russian; the Defender setup puts back deleted files
- TODO: #1017 release/test.sh: Ctrl-C tests signal a release.sh that can be interrupted
- TODO: #1018 Crash dumps: referenced memory live, full memory for local tests
- TODO: #939 Balance the sides by K/D at the match's equipment level
- TODO: #1023 Battery points: progress paid at the delivery; found 5, delivery share 5
- TODO: #1024 Patch 85: pick up a dead player's gun
- TODO: #951 Patch 19's 0.29a3 weapons: melee k_damage 1.5, as every native weapon's
- TODO: #1001 Content: 0.31a2's lower screen shake (shake-031-1)
- TODO: #1011 Content: HK416 and M4A1 kick nearer the AK-12 (recoil-hk416-m4a1-1)
- TODO: #1031 Revert #1011 (HK416/M4A1 recoil) for revision 41

## 2 Nov, 03:58 — TODO: the owner's words (update required)

<!-- Revision 42 (026g-rev42), released 2026-11-02 03:58 UTC. To be worded for players; what it shipped: -->

- TODO: #1026 Admin chat mute: a muted account's lines reach nobody, it is told why
- TODO: #1037 Put #1011 (HK416/M4A1 recoil) back after revision 41
- TODO: #1032 Weapon stats as a table (weapon-stats.tsv); cards written from the configs
- TODO: #1041 Readers of content.tsv edit rows skip stats tables
- TODO: #1044 Admin page: the level field's label says 0 to 100
- TODO: #1028 Scaleform: the render thread's capture walk never reaches a queue being destroyed (patch 93)
- TODO: #1034 Weapon reload rolls: checked, they work as the card shows (notes + re-kit)
- TODO: #1046 Shotguns: Saiga-12 and Vepr-12 armour piercing 0.1 -> 0.3
- TODO: #1043 Dead duplicate keys out of the item configs (dead-keys-1)
- TODO: #1048 A-545: damage 50 and 900 rounds a minute again
- TODO: #1047 Stats tables: list rows, several files a row, entry selectors, key/value tables
- TODO: #1033 Lobby: hold Alt to see a weapon's stats with kit and skills
- TODO: #988 Room lobby: camp @18, no hard-edged ambient boxes at the ceiling
- TODO: #1052 Site: serve every file of damage/ (Rudnya's render was not served)
- TODO: #1045 Patch 85: fix the rev41 late-join desync, simplify the pickup's ammo
- TODO: #1049 Fit the rooms' Leave on Play in every language
- TODO: #1050 re-kit: one name for the weapon states' get_weapon_lexeme
- TODO: #1054 Home page: trimmed download steps, then a short FAQ
- TODO: #1063 Check that a resync converges: world load+save round trip
- TODO: #1040 Shop: smooth Hide owned tick, Hide owned beside Comparing items, no sort (always by level)
- TODO: #1061 Skhid-collect-logs.cmd: logs and the game folder's state in one ZIP to send
- TODO: #1056 Bug-report Discord invite: discord.gg/QUmJg3gBhg
- TODO: #1065 Ragdolls: rest on the bullet collision too (dropped guns no longer sink on Rudnya)
- TODO: #1055 Ammo and throwables as tables (ammo.tsv, throwables.tsv)
- TODO: #1066 Maps: the game's minimap by default, the render on the player's pick
- TODO: #1067 Self-test ragdoll: the arena bounds the Rust statics; replayed calls allowed
- TODO: #1062 Updater: a box per problem of the site's list, its title what failed
- TODO: #1069 Home page: quote the launcher's new box titles
- TODO: #1058 Artefacts as a table (artefacts.tsv); artefacts-1 goes
- TODO: #1068 re-kit 0.26g: the weapon of a kill, a hit and a shot (research)
- TODO: #1059 Character and battery item as tables (character.tsv, battery.tsv)
- TODO: #1051 SR-3M 850 rounds a minute and +5 % movement; Vector armour piercing 0.3
- TODO: #1030 Renderer study: 0.26g frame reference, light shader sources and PCSS prototype
- TODO: #1070 MSBS: full damage to 35 m, 60 % from 70 m (was 20 / 50)
- TODO: #1073 Saiga-12 and Vepr-12: slugs take three, buckshot two only with every pellet
- TODO: #1076 ASh-12: 425 rounds a minute (was 400)
- TODO: #1075 MP7: armour piercing 0.3 -> 0.35
- TODO: #1077 Weapon pickup: a picked gun drops at death, and a drop lasts until that player's next death

## 4 Nov, 08:49 — TODO: the owner's words (update required)

<!-- Revision 46 (026g-rev46), released 2026-11-04 08:49 UTC. To be worded for players; what it shipped: -->

- TODO: #1179 Publish revision 45 patch notes
- TODO: #1191 Fix Medic activation, booster limits and mode notices
- TODO: #1154 Fix bullet lifetime disagreement after snapshot loads
- TODO: #1192 Fix floating-point tails in weapon stat tooltips
- TODO: #1193 Fix battery marker state updates while hidden
- TODO: #1194 Keep hit markers visible when the crosshair is hidden
- TODO: #1157 Stop resync retries from repeatedly adding the clock margin
- TODO: #1195 Balance VSS capacity and falloff; shorten FAMAS reloads
- TODO: #1196 New accounts: AK-74N and Remington 700 kits; the AKM, AKMSU and 10 stash maps
- TODO: #1197 Vostok v0.11: the v0.26g spawn layout
- TODO: #1198 Mode notice: draw its text with the countdown's embedded font

## 4 Nov, 10:11 — TODO: the owner's words (update required)

<!-- Revision 47 (026g-rev47), released 2026-11-04 10:11 UTC. To be worded for players; what it shipped: -->

- TODO: #1201 Mode notice: the countdown's whole text format, its bold cut included
- TODO: #1202 Match drop: always a drop card's roll, whole
- TODO: #1203 Team Deathmatch: a kill scores three times
- TODO: #1204 Mode notice: 10 seconds after play starts

## 4 Nov, 21:29 — TODO: the owner's words (update required)

<!-- Revision 48 (026g-rev48), released 2026-11-04 21:29 UTC. To be worded for players; what it shipped: -->

- TODO: #1206 Drops: never a camouflage or decal the player has
