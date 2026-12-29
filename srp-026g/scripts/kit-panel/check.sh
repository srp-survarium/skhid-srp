#!/usr/bin/env bash
# check.sh <hud.swf> [work dir]: the kit screen's panel (docs/notes/kit-panel.md) in isolated CPU Ruffle
# (KitPanelHarness.as): every slot's picture, the courier's mark, and in every language every text, any
# item's name as a weapon's among them, inside its box. Exits 0 when it says pass; prints its lines.
# check.sh --picture <out.png> <width>x<height> <language> <kit 0..2> [--old] <hud.swf> [work dir]: that
# kit's panel on a screen of that size; --old: the stock panel, as a movie before this one shows it.
# <hud.swf> has its icon sheets (flash_tree.py with_sheets).
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
picture='' size=1280x720 old=0
if [[ $1 == --picture ]]; then
    picture=$2 size=$3 language=$4 kit=$5
    shift 5
    if [[ $1 == --old ]]; then old=1; shift; fi
fi
hud=$(readlink -f "$1")
. "$here/../ruffle_harness.sh"
harness_work "${2:-}"
harness_compile "$here/KitPanelHarness.as" "${size/x/,}" -default-background-color=0x3A4042
cp "$hud" "$work/hud.swf"
"${PYTHON:-python3}" - "$here/../../client-patches/localization" "$here/KitPanelHarness.as" "$here/../content-edit/items.tsv" >"$work/texts.json" <<'P'
import json, pathlib, re, sys
folder, harness, items = map(pathlib.Path, sys.argv[1:])
# the hud's keys and the dictionary's (flash_movies_localizations: pd_head is st_pd_head)
hud = {k: 'st_' + k for k in ('pd_head pd_mask pd_torso pd_back pd_hands pd_legs pd_foot pd_weapon filter_items '
                              'clan_players_level_label player_equipment_level').split()}
hud |= {'pd_artifact': 'st_pd_artefact', 'st_srp_hud_courier': 'st_srp_hud_courier'}
hud |= {k: k for k in re.findall(r'name:"(st_\w+)"', harness.read_text())}
names = [f'st_{row.split(chr(9))[1]}_name' for row in items.read_text().splitlines() if row[:1].isdigit()]
out = {}
for path in sorted(folder.glob('*.tsv')):
    texts = dict(line.split('\t', 1) for line in path.read_text(encoding='utf-8').splitlines() if '\t' in line)
    out[path.stem] = {'texts': {k: texts.get(v, texts.get(v.replace('st_', '', 1), k)) for k, v in hud.items()},
                      'names': sorted({texts[n] for n in names if n in texts})}
json.dump(out, sys.stdout, ensure_ascii=False)
P
harness_display "$size" imagemagick
run=(-p low --no-gui --width "${size%x*}" --height "${size#*x}")
if [[ -n $picture ]]; then
    harness_run KitPanelHarness.log "${run[@]}" -Pmode=picture -Planguage="$language" -Pkit="$kit" -Pold="$old" KitPanelHarness.swf
    wait_for KitPanelHarness.log 'KIT PANEL' 600 || true
    grep -q 'KIT PANEL shown' "$work/KitPanelHarness.log" || { grep -A9 'KIT PANEL' "$work/KitPanelHarness.log" >&2; exit 1; }
    sleep 1
    import -display "$display" -window root "$picture"
    exit
fi
HARNESS_TIMEOUT=600 harness_run KitPanelHarness.log "${run[@]}" -Pmode=check KitPanelHarness.swf
wait_for KitPanelHarness.log 'KIT PANEL RESULT' 6000 || true
harness_stop
harness_report 'KIT PANEL .*' KitPanelHarness.log
grep -q 'KIT PANEL RESULT pass' "$work/KitPanelHarness.log"
