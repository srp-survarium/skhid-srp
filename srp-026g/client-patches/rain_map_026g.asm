; Patch 531 (rain_map.toml): the rain shadow map's fixed inputs.
; render_rain_shadow_map (0x17C2F0) takes its texels, its box, its viewport
; and its depth from one number, the stage's +20h (128 in the game).
bits 32
section .text

; The side: 1024 texels over 1024 m, a metre a texel as the game's.
global rain_map_side
rain_map_side:
    mov dword [esi+0x20], 1024
    jmp 0x17bb4a

; The depth below the map's eye stays the game's 128 x 1.41421 + 200 m: the
; programs' depth offsets are shares of it.
global rain_map_reach
rain_map_reach:
    movss xmm0, [rain_map_reach_side]
    jmp 0x17c48f

; Every caster its material lets in is drawn: what the camera sees of a
; caster (its hi-Z answer, its size on the camera's screen) says nothing of
; what it shelters.
global rain_map_casters
rain_map_casters:
    cmp byte [esp+0x17], 0
    jne 0x17c84b
    jmp 0x17c7ff

section .rodata
align 4
rain_map_reach_side: dd 128.0
