# The calm walk

A man who does not expect anything walks at 1.5 m/s with his rifle lowered, stops, looks round and turns on the
spot. The game has no such walk. It is made of game data alone, with no change of the exe: the clip list and the
speed of a body both belong to the gun in its hands, so there is a **calm rifle**. A man holds it while he is
calm and takes his own rifle when he is startled, and with it the game's own gait.

| | |
|---|---|
| Item | 4600 `ak_74m_calm`, a copy of the AK-74M (`content-edit/calm-rifle-1.json`, by `scripts/calm-walk/make_rifle.py`) |
| Clips | pack `calm-walk` (`scripts/calm-walk/make_pack.py`), `animations/single/weapons/srp_calm/player/` |
| Speed | `parameters/movement_speed_modifier` -0.592: the body goes at 0.408 of its speed, which plays the walk's clip in its own time |
| Not for players | `base_cost` 0 and `drop_weight` 0: no shop sells it, no match gives it |

The AK-74M and the list all rifles share are not changed. The copy is made after every list that edits them, so
a retune of the AK-74M reaches it.

## Which keys play what

The game picks the clip by the way the keys ask for. A calm man never walks at a slant, so two of those entries
carry his start and his stop. `scripts/calm-walk/rifle.py` holds the numbers.

| Keys | Clip | Seconds | Metres |
|---|---|---|---|
| none | stands, looks left and right | 26.6, again and again | 0 |
| forward | walks | 1.23 a cycle of two steps | 1.85 |
| forward and right | sets off | 2.61 | 3.25 |
| forward and left | stops and stands on | 3.99 | 2.46 |
| right, left | turns a quarter on the spot | 3.17 | 0 |

The start ends in the second half of the walk's cycle and the stop begins with its first half, so whoever drives
the body changes over at the middle of a cycle. The turning clips do not turn the body: the view turns, at the
clip's pace.

Whoever plays such a man on the server must give him light clothes: what he wears slows him further, and the
boots then slide.

## What is known

- **Seen in the real game** (23 December 2026, on flat ground, with the same clips, list and speed on the AK-74M
  itself): 1.487 m/s in the middle of the walk, never more than 0.75 m from where the server reckoned him.
- **Not seen:** the change to the other rifle under fire; slopes, on which the game does not set boots to the
  ground (up to 5 degrees it does not show); any other rifle; the calm rifle under its own number.
- **Open:** a man killed with the calm rifle in his hands drops it, and a player can take it as any dropped gun
  (`weapon_pickup.md`): an AK-74M that makes him slow and plays the calm clips. Until the drop is his other
  rifle, or the calm one cannot be taken, this is wrong.
