# Repeated-kill payment limit

PR #691, revised 2026-10-28 after the owner asked to preserve normal play; 2026-12-22, who killed
whom from the games' table.

- In PvP, kills of one enemy pay at most **10 + 2 × that enemy's total enemy kills**.
  A passive feeder still supplies only ten paying kills. An active opponent with six kills
  allows 22, protecting the historical small-match 18-kill case that lost 33% under the flat cap.
- A match with the server's bots and one human skips this per-victim cap (`reward_caps::Farming`);
  with a second human in it, it holds. PvP is not exempt just because its roster is small.
- Headshot, melee, silent and grenade payment counters are reduced in the same proportion.
  Score, displayed kills/deaths and all quest counters retain the original statistics.
- Who killed whom is read from the games' own table in the last trusted world (exe patch 165,
  `srp_validate::world::Deaths`; `kill_weapon.md` 4.5), which the world check holds to the players'
  counters. Every kill of an enemy counts against that enemy: a teammate's, the world's and a
  place's own hand are nobody's. A world without the table names no killer, and every kill pays.
  - Until 2026-12-22 the server paired a kill with its victim only when exactly one place's kills
    rose between two worlds, and kills that fell together paid whole. The limit itself is unchanged,
    but it now finds those too, in every mode: two who feed on the same passive opponent at the
    same moments are each cut to ten.
- It holds in a match each plays alone (Free for All, Catch the Battery, Arms Race) as in one of two
  teams: there every other place is an enemy.
- Every allowance uses the final **original** victim kill count, captured before reducing anyone's
  pay. Otherwise roster order would change the outcome. A victim's late combat counts too.
- `kill_cap.rs` applies the limit; `reward_caps::Payment` owns its payment-only copy and applies
  it before the Research allowance. Unpaid feeding kills do not buy more Research objective pay.
- Active opponents can also collude, and a legitimate player can repeatedly kill a passive
  opponent. This deliberately conservative heuristic does not prove intent.
