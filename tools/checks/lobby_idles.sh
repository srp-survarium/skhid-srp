#!/usr/bin/env bash
set -euo pipefail
common=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")
export LOBBY_FLAKE="git+file://$PWD?dir=srp-026g"
nix shell --impure --expr '
  let pkgs = import (builtins.getFlake (builtins.getEnv "LOBBY_FLAKE")).inputs.nixpkgs
    { system = builtins.currentSystem; };
  in pkgs.python3.withPackages (p: [ p.numpy p.unicorn ])
' --command python3 -I srp-026g/scripts/lobby-idles/check.py \
    "$common/private/idle-poses-069" "$common/private/content-packs" "$CHECK_WORK/pack"
