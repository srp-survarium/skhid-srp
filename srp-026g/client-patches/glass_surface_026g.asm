; glass_layer.surface, in stage_gbuffer::render_models with a surface's
; material record in ESI. Carry requests the Rust handler: only for a
; one-layer material (use_olta, record +0Bh). The generated entry
; preserves EFLAGS and replays the original span.
bits 32
section .text
global glass_surface_one_layer
glass_surface_one_layer:
    cmp byte [esi+0x0b], 0
    jne .rust
    clc
    ret
.rust:
    stc
    ret
