# Sources not yet byte-identical

The best source found so far for families whose rebuild is close to the shipped bytecode but not
identical: the same instructions with another schedule or register choice, or one folded expression.
They are kept here, outside `stock/`, so the work is not lost; `stock/` holds only sources every
permutation of which rebuilds the shipped bytes. To compile one, put it beside `stock/sm_4_0`. What
differs and what was tried is below and in the README's sections "The post-process, SSAO, the
atmosphere and fog" and "The small rest".

| File | State |
|---|---|
| `ssao_hemisphere_stable_radius.ps` | close: the last of its 32 iterations orders three sample coordinates differently (README: what was tried, twice) |
| `filter_fog_ambient_occlusion.ps` | close: one register choice in the inner loop (README: what was tried, twice) |
| `resolve_particles.ps` | differs by 8 listing lines (was 27): the offsets as a 4 x 4 table and the quadrant's `odd ? int2(1, 2) : 0` summed `y + x` match; the corner `3 - sum` is either pushed into the select (`movc -2`, `ine`) when named, or distributed over the table's `*4` (`ineg`, `+12`) when written in the index. Tried: a named corner before, after or inside the loop, `uint`, `& 3`, `max`, `clamp`, `3 - y - x`, `-=`, a dot, 1-D tables with `*4` or `<< 2` |
| `rain_sprite_drops.vs` | close: the drops' fall `v*50*phase - v*(w + 1)*25`; the blob keeps `(w + 1)*25` and `v*50` as their own products, every spelling tried either sinks a constant to the end of its chain or scales `v*50` by `(w + 1)*0.5` |
| `fill_environment_probe_face_diffuse.ps` | close (written again from the blob; the lights' worker's file was not kept): the middle loop's count in `r2.w` where the blob has `r3.w` (50 listing lines). Tried: the direction's components per loop level as floats, as a `float3` or a `float4` filled per level, `rsqrt` written out; the count before or after the sum, the sum and count as one `float4` (and the earlier worker's list in the README's lights section) |
