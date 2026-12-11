# Initial D, Gold Ship and Agnes Tachyon decals

Three cloth decals, built as the ENA and Horo ones (the stock 0.26g flag cloth, specular and fresnel
maps, the Snufkin decal builder), 10,000,000 silver each (`content-edit/items.tsv`). The RGBA PNGs in
`art/` are the inputs for the diffuse textures and the lobby icons.

| Item | Dictionary ID | Decal | Lobby cell | Picture |
|---|---:|---|---|---|
| Initial D | 2679 | 4_85 | [1, 28] | the series' logo, from the vector [Initial D Logo.svg](https://fr.wikipedia.org/wiki/Fichier:Initial_D_Logo.svg) (French Wikipedia): its letters white and a black outline around it, as the anime shows it |
| Gold Ship | 2680 | 4_86 | [1, 29] | the owner's picture (Uma Musume: Gold Ship in sunglasses) |
| Agnes Tachyon | 2681 | 4_87 | [1, 30] | the owner's picture (Uma Musume: Agnes Tachyon) |

```sh
python3 -I srp-026g/scripts/initial-d-uma-decals/make_pack.py \
    --stock /path/to/extracted-4_41 --out /path/to/packs/initial-d-uma-decals-1
```
