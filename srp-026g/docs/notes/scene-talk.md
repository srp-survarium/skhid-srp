# Talks and questions inside a short scene

A short scene (`cutscene`) can hold a talk, in which the players choose what to ask, and put a question to all of
them. The example that the checker's tests compile is
[`crates/mission-content/src/rules/staged/the_halt.kdl`](../../crates/mission-content/src/rules/staged/the_halt.kdl)
with its talk `halt_questions.kdl`: a porter answers what the players ask and then asks them one thing himself.

## Writing a talk for a scene

In the talk's file:

- `staged first-press for=30 idle=12` makes it a scene's talk. `for` (5 to 120 s): after so long it takes no new
  question. `idle` (3 to 60 s): so long with no press ends it.
- `done "Nothing else."`: the answer of a player who has no more to ask. Every staged talk has it, and no `leave`.
- `topic <name> "<the question>"`, with `if=` where it can be asked only later. A topic has its answer either as plain
  steps, which play over the scene's picture, or in one `shot` of its own with all its lines inside it. That shot takes
  no `through`, `players-from` or `players-to`.
- It has no `greet`, `job`, `back`, `on-fight`, `on-away`, `on-dead` or `cleanup`, and no `repeat` on a topic.

In the scene's file, `talk <name>` stands in the steps of a shot (also under `if`), not under `at` or `at-share`, not in
`after` and not in `captions-only`. The camera stays in that shot while the list is up. Give the shot a picture that can
stand for a long time.

## What the players get

- Everybody sees the same list. The first press that the server receives picks the question for the squad; the asker's
  question is a caption with their name for all, and the answer plays for all. It begins as long after the
  press as the question takes to read, from 1.2 to 2 s; no press is taken in that beat. Of two presses at one moment the first one received counts, and
  the other is dropped, not queued.
- While the answer plays no new question is taken: the list is not on the screen, and a press then is dropped. After
  the answer the list is back with the asked question grey; a question whose condition has just come true appears then.
- "Done" counts for that player only. They see that the others are awaited, and still see and hear the answers. A
  player who has pressed it can still ask. The talk ends for all when every player in the match has pressed it. A
  player who leaves is no longer counted.
- The idle time starts anew each time the list becomes pressable again, and at a press of "done". It does not run
  during an answer.
- After the whole time no new question is taken, and an answer that has begun is heard to its end.
- A talk also ends when nothing is left to ask. Nothing that is not yet possible is shown.
- A skip of the scene by the common rule (alone at once, of two the room's owner, of three two) drops the remaining
  questions. While the list is up the use key picks; a scene is skipped during an answer or outside the talk.

The scene's `most` has to hold the talk's `for` and the longest shot of a topic.

## A question to all (`ask`)

`ask` may stand directly in the steps of a shot or in `captions-only`. In a shot everybody is asked, wherever they stand
in the picture. It is open for 15 s and the time to read it, by the scene's clock; three players decide by the majority,
of two and at a tie the room's owner, one alone at once. A skip never answers a question and never puts it on a black
screen: it is asked in the world once the players play again.

## A player who was far off

`far-return 25` in a scene with a `mark`: a player who stands farther than so many metres from the mark when the scene
begins is put back where they stood when it ends, also when it is skipped or broken off. A `teleport` of that player in
`after` wins. One who dies or leaves in between is put nowhere.

## When things go wrong

A scene is not started in a fight: it waits and then plays as `captions-only` (see
[scene-players.md](scene-players.md)). A player who leaves frees their part. A run that begins anew forgets the talk and
every kept place.
