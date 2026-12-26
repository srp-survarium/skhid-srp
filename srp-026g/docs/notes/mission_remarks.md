# What a character says, and how it feels alive

For whoever writes a mission. The checker (`srp-missions check`) tells every fault with its file and line. Without any of the
words below a mission does what it did before.

## Remarks

A `remark` is a friend's comment on what happens: its own name, the character, an event, and one or more `line`s. It is made
once, or again after `again=` seconds. It never talks over a line, a talk or a scene: then it is dropped, unless it is the
tell of an ambush. Most events should have no remark: people are silent more often than they speak.

| Word | What it does |
|---|---|
| `each-once=#true` | Every line is said once a run, and after the last he is silent. A restart from a checkpoint keeps what was said. It needs `again=` and two lines or more |
| `face=<place>` | He turns there before the line |
| `gesture=<name>` `point-at=<place>` | He makes the sign before the line; `point-at=` for a sign that points |
| `after=<seconds>` | So long after the turn and the sign the line comes (3 s at the most). He is silent if he has died meanwhile or somebody else has begun to speak |
| `low=#true` | A low voice: smaller letters, for players within 8 m. With nobody so near he says nothing, and the line is not used up |

A `say` step of a character takes `low=#true` too. A talk has neither: it shows its own words.

```kdl
remark at_the_ford guide enter=ford again=120 each-once=#true low=#true face=far_bank after=1 {
    line "Deep on the left."
    line "Watch the far bank."
}
```

## The one who speaks on the radio

`say radio "..." as=base` shows a name of `shared/looks.kdl` (`name base "Base" faction=army`) over the line in place of the
radio's. A recording of the line is looked for under `base`.

## Events

| Event | When |
|---|---|
| `on hurt=<character>` | A player's fire, blow or grenade takes pain off the character |
| `on aimed=<character>` | A player holds the aim key with the character before him: `within=` metres, `hold=` seconds |

## What a friend notices: `heeds`

In the character's profile; for friends of the players only.

```kdl
profile guide {
    heeds near=4 noises=#true ducks=#true
}
```

| Word | What it does |
|---|---|
| `near=<metres>` | He glances at a player who comes so close, and at one who tells him to wait or to come |
| `noises=#true` | He glances at a shot or a blast within 40 m |
| `ducks=#true` | He gets down where he stands when a bullet strikes by him or hits him, although he can answer |

He glances while he stands, and not while a talk, a pointing arm or an alarm has him.

## A talk that begins as a player walks in

`on enter=<area>` whose rule begins a talk waits until a player in the area has a free line to the speaker, so that no talk
opens through a wall. `in-sight=#false` keeps the old way, and the checker warns of it.
