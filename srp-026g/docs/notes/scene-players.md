# Players as actors of a short scene

A short scene (`cutscene`) can have the match's players in it. The example scene that the checker's tests compile is
[`crates/mission-content/src/rules/players/the_gate.kdl`](../../crates/mission-content/src/rules/players/the_gate.kdl):
a porter meets one, two or three players, hands the first of them a thing and sends them on.

## Writing one

- `players most=3` in the scene: so many places for actors, `player_1` to `player_3`. `player_1` is the living player
  nearest to the scene's `mark` when it starts (as near: the one of the lower place), then `player_2` and `player_3`.
  Who is dead or down is no actor. A player beyond the places stays where he stands and sees the scene.
- A player is told, in the steps of a shot or of `after`: `teleport` (before the scene: at the head of a shot that comes
  out of black, `through=black`), `go`, `face`, `act`, `gesture`, `pose`, and `pair` with a character. A character can
  `face` him and a camera can name him (`close=player_2`, `with=player_1`, `look-at=player_1`).
- `after { }`: what is done behind the last black: where each actor stands when the scene is over.
- Start a walk before its shot needs it: `at <seconds> { go player_2 ... }`, a little after one another, so that the
  three do not move on one picture. A `go` in the shot's own run of steps is waited for.
- `shot ... players-from=2` is shown only with two actors or more, `players-to=1` only with one. A shot whose camera
  names a player is left out by itself where he is not there, and so is every step about him. The checker prints the
  scene's length with each number of players and refuses a shot that no number shows, and a number with no shot.
- `shot through=own-eyes for=4`: no camera of the scene: each player sees through his own eyes while his scene goes on
  (`face` turns him). The picture goes over to it and back without a black.
- `most=` is the scene's longest time, as long as its author says: the checker refuses a scene that takes longer in
  any language. One shot lasts 25 s at the most.
- To turn a player's own eyes, `face player_1 at=` in the `through=own-eyes` shot, at its head or in an `at` block.
- What the story gives in a scene it gives after it, in its own steps: a skipped scene loses nothing.

## What an actor does and does not

- He is calm while the scene holds him: he walks at the calm pace and holds his gun as the mission's calm people do.
  He walks forward only: to look back he stops, looks, and walks on.
- `pose` gives him the stance (standing or crouched) and whether his gun is put away, not the pose's clip.
- A motion of two with a character (`pair porter player_1`): the player stands where he is and the character comes to
  him, so set the two near each other. The character's place is by the way the player heads: tell the player to
  `face` the character first. The motion begins once the player has turned (two seconds are waited for at the most,
  then he is met as he stands).

## When things go wrong

| What | What happens |
|---|---|
| Not everybody near, a living enemy within `calm-within` of the mark (calm or not), a player down, seen by a foe or shot at | The scene waits, then plays as captions: nobody is moved or told anything |
| An actor dies or leaves | He is let go; what is of him is left out; the scene goes on |
| He comes back | He sees the scene as anybody does; he is no actor of it |
| Skipped: alone at once, of two by the room's owner, of three by two | What the scene changes and the `after` steps are done in the black, without its pictures and lines; then everybody is let go. A question or a talk of the rest comes once the players play again |
| The run begins anew | Nobody is an actor |

Health, wounds, rounds and what is carried are untouched by all of it.
