#!/usr/bin/env bash
# Rebuild filmic-meter, check the pack that build-content consumes, and what its curve does to colour.
set -euo pipefail
. release/lib.sh
load_env SKHID_PACKS_DIR
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
tools/dev python3 srp-026g/shaders/filmic_meter_pack.py "$SKHID_PACKS_DIR/three-maps-021-lighting-29" "$tmp/filmic-meter-3"
diff -r "$tmp/filmic-meter-3" "$SKHID_PACKS_DIR/filmic-meter-3"
expected=$(awk -F '\t' '$1 == "pack" && $2 == "filmic-meter@3" {print $3}' release/content.tsv)
echo "$expected  $tmp/filmic-meter-3/pack.json" | sha256sum --check
# numpy from the dev shell's nixpkgs, read from the lock: getFlake would copy the repository into the store
python=$(nix build --no-link --print-out-paths --impure --expr '
  let lock = builtins.fromJSON (builtins.readFile ./srp-026g/flake.lock);
    pkgs = import (builtins.fetchTree lock.nodes.${lock.nodes.root.inputs.nixpkgs}.locked)
      { system = builtins.currentSystem; };
  in pkgs.python3.withPackages (p: [ p.numpy ])
')
"$python/bin/python3" -B srp-026g/shaders/filmic_colour_proof.py "$SKHID_PACKS_DIR" "$tmp/filmic-meter-3"
