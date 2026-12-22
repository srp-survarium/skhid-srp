; Patch 385 (first_person_emission.rs): render_opaque_models (0x1AB5A0)
; draws the world's emission in the stage's own call and the first person's
; in the call vostok/emission.rs makes in the first-person pass, which sets
; EMISSION_PASS to 1 around it; at 2 the frame's emission is drawn (patch 451). At the top of the loop (emission.surface)
; each entry goes to its own pass's call: a first-person surface
; (first_person_026g.inc) to the first person's, any other to the world's.
; It runs for every opaque surface of the frame, twice, so it decides here,
; with every register kept, before the game reads the surface and its
; material. EDX the list's entry; skipped is the loop's next entry.
bits 32
section .text
%include "first_person_026g.inc"
extern EMISSION_PASS

global emission_surface
emission_surface:
    push eax
    mov eax, [edx]
    JUMP_IF_FIRST_PERSON eax, eax, .first_person
    cmp byte [EMISSION_PASS], 0
    je .drawn
.skipped:
    pop eax
    jmp 0x1ab727
.first_person:
    cmp byte [EMISSION_PASS], 1
    jne .skipped
.drawn:
    pop eax
    mov edi, [edx]
    mov ebx, [edi+0x38]
    jmp 0x1ab68a
