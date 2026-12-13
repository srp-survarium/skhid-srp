BITS 32
section .text
global overlap_pairs_body

; Patch 371: bullet_physics_world::tick (0x75550), the body of its loop over
; every pair of character controllers (0x75744), entered with `mov ecx,[ebp-8]`
; / `mov edx,[ebp-34h]` displaced. The original builds both feet transforms
; and tests the overlap (0x75340) before it reads the teams, and does nothing
; for a pair of one team or a pair that does not overlap. Both are told here
; from the controllers alone, and such a pair goes to the loop's step
; (0x75854); any other pair runs the original body from 0x7574A.
;
; A pair overlaps when two segments, each feet +- 0.12 m along the body's up,
; come closer than 0.76 m. The feet are the position (+B0h) less half the
; capsule's height along y, so two positions over 2 m apart overlap only with
; capsules over 1.6 m apart in height (they are 1.8 and 1.1 m). A NaN compares
; unordered and takes the original body.
;
; EBP is tick's frame: [ebp-8] the first controller's place in the kept list,
; [ebp-34h] the list, [ebp-14h] the second's index. The original loads EAX,
; ESI and EDI again at 0x7574A and the loop's step reads only the frame.
TEAM     equ 0x2c781
POSITION equ 0xb0

overlap_pairs_body:
    mov ecx, [ebp-0x8]
    mov edx, [ebp-0x34]
    mov eax, [ebp-0x14]
    mov esi, [ecx]
    mov edi, [edx+eax*4]
    mov al, [esi+TEAM]
    cmp al, [edi+TEAM]
    je .next
    movss xmm0, [esi+POSITION]
    subss xmm0, [edi+POSITION]
    movss xmm1, [esi+POSITION+4]
    subss xmm1, [edi+POSITION+4]
    movss xmm2, [esi+POSITION+8]
    subss xmm2, [edi+POSITION+8]
    mulss xmm0, xmm0
    mulss xmm1, xmm1
    mulss xmm2, xmm2
    addss xmm0, xmm1
    addss xmm0, xmm2
    comiss xmm0, [far_squared]
    ja .next
    jmp 0x7574a
.next:
    jmp 0x75854

section .rodata
align 4
far_squared: dd 4.0
