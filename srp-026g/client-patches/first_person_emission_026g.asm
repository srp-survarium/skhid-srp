; Patch 385 (first_person_emission.rs): render_opaque_models (0x1AB5A0)
; draws the world's emission in the stage's own call and the first person's
; in the call vostok/emission.rs makes in the first-person pass, which sets
; EMISSION_PASS to 1 around it. A frame the temporal resolve draws (patch 451) has the world's in two
; calls: 2, before the resolve, all but one-layer glass, and 3, the stage's own call, that glass alone, whose
; see-through texels are laid over the resolved picture (patch 447). At the top of the loop (emission.surface)
; each entry goes to its own pass's call: a first-person surface
; (first_person_026g.inc) to the first person's, any other to the world's; emission.material, with the
; surface's material found, tells the glass from the rest.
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
    cmp byte [EMISSION_PASS], 1
    jne .drawn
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

; ESI the surface's material record: +0 it has an emission, +0Bh it is one-layer glass (use_olta).
global emission_material
emission_material:
    cmp byte [esi], 0
    je .none
    cmp byte [EMISSION_PASS], 2
    jb .drawn
    ja .glass_alone
    cmp byte [esi+0x0b], 0
    jne .none
.drawn:
    jmp 0x1ab6c6
.glass_alone:
    cmp byte [esi+0x0b], 0
    jne .drawn
.none:
    jmp 0x1ab727
