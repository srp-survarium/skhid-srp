#!/usr/bin/env bash
# bot_foliage.sh: tools/check's bot-foliage: the unit tests of the script that makes the bots' bushes and grass files, its
# `--check` among them (a file that lists every bots' project, one that leaves a project out, one that lists a map as empty).
# It does not see the real files: they are private, not in the repository, so it says nothing of them. The release checks its
# own (`bot_data_names_every_map` of release/lib.sh, in the preflight and in `release/bot-data check`).
set -euo pipefail
cd "$(dirname "$0")/../.."
python3 -B -m unittest discover -s srp-026g/scripts/foliage-volumes -p 'test_*.py'
echo "bot-foliage: the script's tests pass. NOT CHECKED: the real bot-foliage.json and bot-grass.json (private files)"
