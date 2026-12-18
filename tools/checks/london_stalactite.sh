#!/usr/bin/env bash
# Check the edit on the complete mounted London projects, including their mode copies.
set -euo pipefail
. release/lib.sh
load_env SKHID_STOCK_DB SKHID_PACKS_DIR
script=srp-026g/scripts/london-stalactite
bin=$(game_data_bin)
"$bin" get --db "$SKHID_STOCK_DB" --out "$CHECK_WORK/stock" --paths "$script/stock-paths"
use_patches live
read_patch_list
# The parking paint arrived with London. Read that original texture in
# isolation so later packs or the installed scene cannot become inputs.
paint=resources.db.patch_14
cache_rows "$(awk -v patch="$paint" '$1 == patch' <<<"$BASE_FROM")" "$BASE_LIST"
"$bin" get --db "$PATCH_CACHE/$paint" --out "$CHECK_WORK/paint" --paths "$script/london-paths"
cp -R "$CHECK_WORK/paint/." "$CHECK_WORK/stock/"
layers=(--db "$(players_db)")
while read -r name _; do
    [[ -n $name ]] && layers+=(--patch "$PATCH_CACHE/$name")
done <<<"$LIST"
edit=srp-026g/scripts/content-edit/london-stalactite-1.json
python3 -c 'import json,sys; print(*json.load(open(sys.argv[1]))["append_entry"][0]["files"], sep="\n")' "$edit" >"$CHECK_WORK/paths"
projects=$CHECK_WORK/mounted
"$bin" get "${layers[@]}" --paths "$CHECK_WORK/paths" --out "$projects"
if ! grep -aqF 'level/09/srp/calcite_crossing' "$projects/projects/v032a_level_09/day_4/client_project"; then
    python3 srp-026g/scripts/content-edit/content_edit.py "$edit" "$projects" "$CHECK_WORK/edited" >"$CHECK_WORK/edit.log"
    projects=$CHECK_WORK/edited
fi
python3 "$script/check.py" "$CHECK_WORK/stock" "$SKHID_PACKS_DIR" "$projects"
