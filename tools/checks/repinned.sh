#!/usr/bin/env bash
# repinned.sh <pack> <built version> <shipped version>: the version release/content.tsv ships has the files of the one its
# source builds. Its pack.json alone is another: the files it goes over are players', of a released version of the same
# pack (release/build), not those before it.
set -euo pipefail
. release/lib.sh
load_env SKHID_PACKS_DIR
pin=$(awk -F '\t' -v name="$1@$3" '$1 == "pack" && $2 == name {print $3}' release/content.tsv)
echo "$pin  $SKHID_PACKS_DIR/$1-$3/pack.json" | sha256sum --check
diff -r "$SKHID_PACKS_DIR/$1-$2/files" "$SKHID_PACKS_DIR/$1-$3/files"
