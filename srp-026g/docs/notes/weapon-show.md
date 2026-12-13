# A weapon shown while aimed keeps its body (patch 91)

The owner's screenshot (2026-11-01): after a resync the held rifle's body was gone; only the
sight and the hands were drawn. The proof is `client_patch.md` section 3.60.

## The rule

- **A weapon shown is drawn whole:** its body and its idle sight, whatever its "scope view" byte
  (+181Eh) says when it is shown.
- **The next frame aims:** the stock draw puts the aimed sight in, and takes the body out (and
  hides the hands) only for an optic with `hide_weapon_on_aim` (the full-screen scopes: PSO-1,
  ACOG, Leupold, ...). A red dot (EOTech, Aimpoint, Cobra, Docter, DeltaPoint: 101 of the 188
  scope configs of revision 39's data) keeps the gun under its aimed sight, as it does without a
  resync.
- **Releasing the aim** gives the idle sight and the body back, for both kinds of optic.
- **When a weapon is shown aimed:** a world load (a resync, a late join, the first world) shows
  the held weapon with the world's +181Eh; that is where the body was lost.

## What it does not change

- **Drawing only.** +181Eh is the world's (serialized, in the world's hash): the patch never
  writes it, nor anything a match computes. No `simulation_changes.tsv` row; games with and
  without it play together.
- **Other players' weapons** and a weapon shown without its scope view were already drawn this
  way: the same as before.
- **A weapon hidden while aimed** was not fixed here: patch 309, below.

# A weapon hidden while aimed leaves nothing in the scene (patch 309)

The owner, 2026-12-06: "sometimes after a match your weapon from previous match is floating in
the air", "and actually always on top through all walls". The proof is `client_patch.md` section
3.133.

## What it was

- **The gun's body, left in the scene.** weapon::on_hide while the aimed sight is in the scene
  takes the aimed sight out and, under a red dot, not the body (0x243FE0 tests +181Dh alone, where
  0.10b also tested `hide_weapon_on_aim`); out of first person it takes neither out.
- **A match's end hides the weapon.** A match that ends, or whose connection is lost, while the
  player aims takes the player out of the world with the aim still drawn.
- **The scene outlives the match.** The match world's scene is made once a run, and nothing
  empties it between matches: the body is drawn in every later match, where the player stood.
- **Over every wall.** A first-person gun is drawn in the first-person pass, after the world.

## The rule

- **A weapon hidden leaves nothing of it in the scene**, aimed or not, with any optic, in first
  person or not.
- **How:** a weapon hidden while aimed is first put back to idle by the game's own code for the
  aim's release, then hidden as an idle one.
- **Drawing only:** nothing a match computes; games with and without it play together.

## Seeing it

- `srp_patches.log`: `weapon_hide: a weapon hidden while aimed: put back to idle first (the game's
  hide would leave its body in the scene)` each time the fix acts.
- `weapon_hide: a weapon freed with its body still in the scene`: a weapon freed with a model the
  scene still draws. With the fix there should be none: a line is a way in not known yet.
