; Patch 238 (build 2777): renderer::sort_models in the same order, without its
; entries' reference counts (rust/patches/src/sort_surfaces.toml's `code`
; hook; sort_surfaces_026g.c; README "The render list's sort, the same
; order").
;
; sort_surfaces_sort_models (0x13C160, the whole function; [esp+4] the
; instances, a buffer_vector of render_surface_instance pointers, [esp+8] the
; stage, [esp+0Ch] by LOD in its low byte; ret 0Ch): the room for the sort
; per instance taken off the stack as the original takes it
; (_alloca_probe_16: EAX the bytes, the pages touched in order), then the C
; sort; EBX, ESI, EDI and EBP kept.
bits 32
section .text

extern sort_surfaces
%define ALLOCA_PROBE_16 0x424CA0
%define ROOM 24                 ; per surface: sort_surfaces_026g.c's entry

global sort_surfaces_sort_models
sort_surfaces_sort_models:
    push ebp
    mov ebp, esp
    push ebx
    push esi
    push edi
    mov ecx, [ebp + 8]
    mov eax, [ecx + 4]
    sub eax, [ecx]
    sar eax, 2
    imul eax, eax, ROOM
    call ALLOCA_PROBE_16
    mov eax, esp
    push eax                    ; the room
    movzx eax, byte [ebp + 10h]
    push eax                    ; by LOD
    push dword [ebp + 0Ch]      ; the stage
    push dword [ebp + 8]        ; the instances
    call sort_surfaces
    lea esp, [ebp - 12]
    pop edi
    pop esi
    pop ebx
    pop ebp
    ret 0Ch
