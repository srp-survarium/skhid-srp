# Sources not yet byte-identical

The best source found so far for families whose rebuild is close to the shipped bytecode but not
identical: the same instructions with another schedule or register choice, or one folded expression.
They are kept here, outside `stock/`, so the work is not lost; `stock/` holds only sources every
permutation of which rebuilds the shipped bytes. To compile one, put it (and `blur_common.h` for
the blurs) beside `stock/sm_4_0`. What differs and what was tried is in the README's section "The
post-process, SSAO, the atmosphere and fog".

| File | State |
|---|---|
| `ssao_hemisphere_stable_radius.ps` | close: the last of its 32 iterations orders three sample coordinates differently |
| `blur_horizontally.ps`, `blur_vertically.ps` | 8 of 16 identical each; the 8 with `CONFIG_TNORMAL` lay the position's lanes out differently |
| `filter_fog_ambient_occlusion.ps` | close: one register choice in the inner loop |
| `resolve_particles.ps` | differs: fxc folds the corner index `3 - (y + x)` another way |
| `rain_sprite_drops.vs` | close: the drops' fall `v*50*phase - v*(w + 1)*25`; the blob keeps `(w + 1)*25` and `v*50` as their own products, every spelling tried either sinks a constant to the end of its chain or scales `v*50` by `(w + 1)*0.5` |
