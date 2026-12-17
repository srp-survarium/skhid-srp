; Patch 399: two walks of the render thread that redo the same work, done once
; (rust/patches/src/render_repeats.toml's `code` hooks; README "The previous
; cascade's cull and the frame's clear, once a model").
;
; check_render_repeats_026g.py runs both in the build beside the original exe.
bits 32
section .text

; render_surface_instance
%define SURFACE_MODEL 3Ch       ; the model instance it is a surface of
%define SURFACE_MASK 44h        ; the passes it is drawn in (bit 1: the camera's)
%define SURFACE_TRANSFORM 50h   ; its world matrix
%define SURFACE_IN_FRUSTUM 62h  ; seen by the camera's cull this frame (the streaming reads it)

; ---------------------------------------------------------------------------
; The previous cascade's cull: its predicate asked once a run of surfaces of
; one model and transform.
;
; prepare_visibile_objects (0x1750C0) of sun cascades 1 to 3, with
; r_csm_cull_in_previous_cascade (0xA71A36, on), leaves out of the cascade's
; casters each surface the nearer cascade holds whole: remove_if (0x176280:
; find_if 0x176560, then remove_copy_if 0x1763A0) with
; remove_model_if_fully_in_frustum_predicate (0x173FC0). Of the surface the
; predicate reads its model (+3Ch) and transform (+50h) alone: the model's box
; (its virtual get_aabb, a copy of a box the model holds), moved by the
; transform, then that box and the box moved along the sun tested against
; the nearer cascade's frustum. A model's surfaces share both, and the cull
; lists them one after another (get_surfaces pushes a model's surfaces
; together; the filters before keep the order), so the game asks the same
; question once for each surface.
;
; Here the walk is remove_if's: each surface in order, the kept ones written
; forward over the list as remove_copy_if writes them; but a surface whose
; model and transform are the last asked surface's takes that answer, and a
; yes counts in the statistics as the predicate's own yes does. The answer is
; kept for one walk, on this function's stack: the predicate (the sun and the
; nearer cascade's frustum) is the walk's, and no model or transform changes
; during it (prepare runs inside the render thread's frame, after the scene's
; commands; every model in the list is held by the scene, which lets one go
; only by a command). With r_async_shadow_culling the cascades' prepares run
; on the task pool at once, each walk with its own.
;
; As remove_if: [esp+4] the first, [esp+8] the predicate by value (the sun's
; direction xyz, the nearer cascade's cuboid), ESI the end; EAX the new end,
; a plain `ret`. EBX ESI EDI EBP kept; ECX EDX, the flags and the XMM
; registers changed (the predicate's own).

%define PREDICATE 0x173FC0      ; remove_model_if_fully_in_frustum_predicate::operator(): EAX it, EDI the surface; AL
%define STATISTICS 0x226048C    ; the render statistics
%define FULLY_IN_PREVIOUS 38E8h ; their count of the predicate's yes

global previous_cascade_remove_if
previous_cascade_remove_if:     ; the call from 0x1753B6
    push ebx
    push ebp
    push edi
    sub esp, 12                 ; the last asked: [esp] its model, +4 its transform, +8 its answer
    mov ebx, [esp + 28]         ; the first
    mov ebp, ebx                ; where the next kept surface goes
    cmp ebx, esi
    je .done
    mov edi, [ebx]
    mov eax, [edi + SURFACE_MODEL]
    mov ecx, [edi + SURFACE_TRANSFORM]
    jmp .ask
.surface:
    mov edi, [ebx]
    mov eax, [edi + SURFACE_MODEL]
    mov ecx, [edi + SURFACE_TRANSFORM]
    cmp eax, [esp]
    jne .ask
    cmp ecx, [esp + 4]
    jne .ask
    cmp byte [esp + 8], 0
    je .keep
    mov eax, [STATISTICS]
    inc dword [eax + FULLY_IN_PREVIOUS]
    jmp .step
.ask:
    mov [esp], eax
    mov [esp + 4], ecx
    lea eax, [esp + 32]         ; the caller's predicate
    call PREDICATE
    mov [esp + 8], al
    test al, al
    jnz .step
.keep:
    mov [ebp], edi
    add ebp, 4
.step:
    add ebx, 4
    cmp ebx, esi
    jne .surface
.done:
    mov eax, ebp
    add esp, 12
    pop edi
    pop ebp
    pop ebx
    ret

; ---------------------------------------------------------------------------
; The frame's clear of the surfaces' in-frustum byte: a static model's
; without the virtual call.
;
; renderer::render (0x13D31B), before the visibility stage, clears the byte
; +62h of every scene model's surfaces the camera may draw (mask bit 1), which
; frustum_culling (0x1B7949) sets on the surfaces it selects and the texture
; streaming reads (the proxy's slot +0Ch, 0x1C8D0A). The clear (0x150460)
; asks each model of the scene's list for its surfaces through the virtual
; get_surfaces (+58h; all LODs, mask 1) into a buffer, a push_back each, then
; writes the byte of each.
;
; A static_render_model_instance's get_surfaces (0x16F390) with all LODs
; lists its surface array (+298h; the count the byte +294h, 64h bytes each)
; in order, the surfaces whose mask has bit 1. Here such a model's bytes are
; written straight from that array: the same surfaces in the same order. Any
; other kind is asked as before. EBX the model; ESI, EDI and EBP the loop's,
; kept; EAX, ECX and EDX as the loop leaves them before it writes them again.

%define CALL_BACK 0x150501      ; the game's call of get_surfaces (push 0 ...): EAX the vtable, EDX its slot
%define CLEARED_BACK 0x15053D   ; the loop's step to the next model (mov eax,[ebp-14h])
%define GET_SURFACES 58h        ; render_model_instance's get_surfaces slot
%define STATIC_GET_SURFACES 0x16F390
%define STATIC_SURFACES 298h    ; static_render_model_instance's surface array
%define STATIC_SURFACE_COUNT 294h
%define SURFACE_SIZE 64h

global scene_clear_static_in_frustum
scene_clear_static_in_frustum:  ; the jump from 0x1504FC: EBX the model
    mov eax, [ebx]
    mov edx, [eax + GET_SURFACES]
    cmp edx, STATIC_GET_SURFACES
    jne CALL_BACK
    movzx ecx, byte [ebx + STATIC_SURFACE_COUNT]
    mov eax, [ebx + STATIC_SURFACES]
    test ecx, ecx
    jz CLEARED_BACK
.surface:
    test byte [eax + SURFACE_MASK], 1
    jz .next
    mov byte [eax + SURFACE_IN_FRUSTUM], 0
.next:
    add eax, SURFACE_SIZE
    dec ecx
    jnz .surface
    jmp CLEARED_BACK
