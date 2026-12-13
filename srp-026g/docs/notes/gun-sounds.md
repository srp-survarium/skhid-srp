# Weapon firing sounds

The 103 weapon items take their firing events from the matching 0.69d weapon. The two
views in `scripts/sounds-069/guns.tsv` are ordered as in the donor's
`states.fire.sounds`. Each list contains the normal firing events followed by the
suppressed events. The 103 items share 68 normal first- and third-person mix pairs.
The TOZ-122 keeps the pump events that its 0.26g fire animation calls after the shot.

The remodel spec identifies the nine items with replaceable factory silencers (the plain MP7's since
2026-12-08). Their
default firing event is the donor's suppressed composite. Fitting a muzzle device
selects the normal composite in each view through `data/srp_muzzle_shot`. An optic
alone leaves the silencer in place. Permanently suppressed weapons such as the VAL
already name their suppressed recordings in the donor's normal list.

`scripts/sounds-069/make_guns.py` builds the sound pack from the extracted donor sound
resources, the immutable `gun-sounds-069d@1` conversion and the weapon configs used as
edit inputs. Run it with `--donor`, `--previous`, `--live`
and a new pack directory as `--out`. It writes the config changes to
`scripts/content-edit/gun-sounds-069d-1.json`. The converted resources use the
`v069d/` sound namespace and their own distance presets. A sample with a pitch offset
is resampled and its RMS envelope rebuilt so the 0.26g player hears that pitch.

**Room acoustics.** Build version 3 with `--room-zones --version 3` to preserve the
donor room tags and their complete resource trees. Patch 269 selects the recorded
response at playback. Both current views and all muzzle states use this path.
See [Room acoustics](room-acoustics.md) for map coverage and fallback behavior.
