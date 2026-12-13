; Patch 326: what a caster's material says to the sun cascades' cache, kept
; in the caster as it is pushed (rust/patches/src/shadow_caster_find.toml's
; `code` hook; the reader is vostok/shadow_casters.rs, the split's walk).
;
; stage_shadow_direct::execute asks is_cached_caster (0x172BF0) about every
; caster of every cascade at its split, after all the cascades are culled:
; the caster's surface (+38h), that surface's material (+1Ch) and its record
; for the surface's vertex type (+48h; 0x16B070), the record's wind_motion
; (+5: not kept in cascade 0) and vertex type (+24h: 8, 10h, 20h and 40h, the
; skinned ones, never kept), then the model's movable byte (+115h). By the
; split those objects were last read several culls earlier.
;
; prepare_visibile_objects pushes each caster into the cascade's list at
; 0x17556B (call push_back 0x176000: ESI the list, EDI its own copy of the
; caster, 8 bytes: the surface, the crosses-edge byte, three bytes of its
; frame nothing reads), moments after its filter and its sort read the same
; record. That call comes here: the record's answer goes into the copy's
; byte +5, then push_back itself, which copies all 8 and returns to prepare.
;
; Only what cannot change by the split is kept. A surface's material and its
; records are made before the model is handed out and never written again.
; The model's movable byte (game code's) and the console's use_one_material
; (0x1F1D991: every surface with the default material's record) are written
; with no regard to the render thread's frame: the split reads both itself,
; when the game does, and a surface with no material of its own (the default
; material's record) is left to the game's function there.
;
; As the call it replaces: ECX and EDX are kept for push_back, which leaves
; every register and the flags as it does in the game. Only general
; registers and its own stack: prepare may run on the task pool
; (r_async_shadow_culling), each cascade its own list.
; check_shadow_caster_find_026g.py runs the push and the split in both exes.
bits 32
section .text

%define PUSH_BACK 0x176000      ; buffer_vector<caster_model>::push_back: ESI the list, EDI the caster
; fields_026g.tsv's
%define INSTANCE_SURFACE 38h    ; render_surface_instance.surface
%define SURFACE_MATERIAL 1Ch    ; render_surface.material
%define SURFACE_VERTEX_TYPE 48h ; render_surface.vertex_type
%define WIND_MOTION 5           ; material_effects.wind_motion
%define VERTEX_TYPE 24h         ; material_effects.vertex_type
%define KEPT 5                  ; caster_model.kept
%define KEPT_NONE 0             ; no material of its own: the game's function is asked
%define KEPT_PLAIN 80h          ; a material every cascade's cache keeps
%define KEPT_WIND 81h           ; wind_motion: not kept in cascade 0
%define KEPT_SKINNED 82h        ; a skinned vertex type: never kept

extern engine_material_effects_record   ; (material, vertex type): its record

global shadow_caster_kept_push
shadow_caster_kept_push:        ; the call from 0x17556B
    push ecx
    push edx
    mov eax, [edi]              ; the caster's surface instance
    mov eax, [eax + INSTANCE_SURFACE]
    mov dl, KEPT_NONE
    mov ecx, [eax + SURFACE_MATERIAL]
    test ecx, ecx
    jz .kept
    push dword [eax + SURFACE_VERTEX_TYPE]
    push ecx
    call engine_material_effects_record
    add esp, 8
    mov ecx, [eax + VERTEX_TYPE]
    mov dl, KEPT_SKINNED
    cmp ecx, 8
    je .kept
    cmp ecx, 10h
    je .kept
    cmp ecx, 20h
    je .kept
    cmp ecx, 40h
    je .kept
    mov dl, KEPT_WIND
    cmp byte [eax + WIND_MOTION], 0
    jne .kept
    mov dl, KEPT_PLAIN
.kept:
    mov [edi + KEPT], dl
    pop edx
    pop ecx
    jmp PUSH_BACK
