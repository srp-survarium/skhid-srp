# Reference SMAA 1x library and tables from https://github.com/iryoku/smaa
# Keep the upstream license with the build inputs. No generated tables in git.
{ pkgs ? import <nixpkgs> { } }:
let
  rev = "71c806a838bdd7d517df19192a20f0c61b3ca29d";
  get = path: hash: {
    name = builtins.baseNameOf path;
    path = pkgs.fetchurl {
      url = "https://raw.githubusercontent.com/iryoku/smaa/${rev}/${path}";
      inherit hash;
    };
  };
in pkgs.linkFarm "smaa-${rev}" [
  (get "LICENSE.txt" "sha256-K4SLZ7pQrEC1PhHPHM2u4qGQyoO0ZSy6aVpfHOgfUq4=")
  (get "SMAA.hlsl" "sha256-TbU9ku8LRWYfhFAwNYn/q86Tw1LK5CgqbzLdK4Dvvrk=")
  (get "Textures/AreaTex.h" "sha256-GTO/Q86GunH37V8PqUsUhhDGNNwzlbm8Z6gX1R7nOvI=")
  (get "Textures/SearchTex.h" "sha256-H6wxWrX4e2AIPJuDh68X8FYgTT0b8hUA8qzFs+jBo3o=")
]
