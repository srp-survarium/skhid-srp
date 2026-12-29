; Patch 436 (kept_shadow_casters.toml). stage_lights::render_to_hw_shadowmap
; leaves a caster the hi-Z answered occluded for the camera out of a shadow
; face, unless the light waits for its first draw. A face that is drawn once
; and kept (the light's static_shadows, +271h) takes every caster: what the
; camera saw when the face was drawn is not in the picture it keeps.
bits 32
section .text

global kept_shadow_caster_occluded
kept_shadow_caster_occluded:
    cmp byte [edx+0x271], 0
    jne 0x190e73
    cmp byte [edx+0x2a8], 0
    je 0x190ed8
    jmp 0x190e73
