; Patch 263, 0.26g. Evaluate the three components of a bullet's position and
; velocity together. Each lane uses the same operands, in the same order, as
; the game's scalar SSE. All inputs are read before writing the regular path's
; result. The exceptional, nearly vertical path runs the original instructions
; (in particular its velocity helper can read Z after writing Y).
bits 32
section .text

; IEEE-754 words from the stock formulas, embedded as immediates so the
; helpers also work when the Windows loader moves the game image.
%define EPSILON_BITS  0x3727C5AC
%define HALF_BITS     0x3F000000
%define ONE_BITS      0x3F800000

; A gravity vector has only 12 readable bytes. Duplicate Z in the unused
; lane so that every packed operation raises exactly the scalar FP exceptions.
%macro load_gravity 1
    movss %1, [edx + 8]
    shufps %1, %1, 0
    movlps %1, [edx]
%endmacro

; These fields are followed by another dword in the same bullet record.
%macro load_state_xyz 2
    movups %1, [ecx + %2]
    shufps %1, %1, 0A4h         ; X, Y, Z, Z
%endmacro

; EAX the destination, EDX gravity, [esp+4] the bullet and [esp+8] the time.
; ECX remains the bullet at return. The stock condition uses abs(Z² + X²).
; A sum of squares is nonnegative or NaN (unordered with either sign).
%macro start_motion 1
    mov ecx, EPSILON_BITS
    movd xmm1, ecx
    mov ecx, [esp + 4]
    load_state_xyz xmm2, 34h    ; start velocity
    movaps xmm3, xmm2
    mulss xmm3, xmm2
    movaps xmm0, xmm2
    shufps xmm0, xmm0, 0AAh
    mulss xmm0, xmm0
    addss xmm0, xmm3
    comiss xmm1, xmm0
    ja %1
%endmacro

%macro store_xyz 1
    movq [eax], %1
    movhlps %1, %1
    movss [eax + 8], %1
%endmacro

global bullet_motion_position
bullet_motion_position:
    start_motion .vertical
    load_state_xyz xmm0, 28h    ; start position
    movss xmm1, [esp + 8]
    shufps xmm1, xmm1, 0
    movaps xmm4, xmm2
    mulps xmm4, xmm1
    addps xmm0, xmm4
    mulps xmm1, xmm1
    mov ecx, [ecx + 6Ch]
    lea ecx, [ecx + 0x80000000] ; flip resistance's sign bit without changing flags
    movd xmm3, ecx
    shufps xmm3, xmm3, 0
    mov ecx, HALF_BITS
    movd xmm4, ecx
    shufps xmm4, xmm4, 0
    mulps xmm1, xmm4            ; time squared times one half
    mov ecx, [esp + 4]
    mulps xmm2, xmm3            ; keep the two rounded products separate
    mulps xmm2, xmm1
    addps xmm0, xmm2
    load_gravity xmm3
    mulps xmm3, xmm1
    addps xmm0, xmm3
    store_xyz xmm0
    lea esp, [esp - 18h]
    add esp, 18h                ; same return flags as the stock frame teardown
    ret 8
.vertical:
    sub esp, 18h                ; the stock position helper's locals
    jmp 0x32CB5C

global bullet_motion_velocity
bullet_motion_velocity:
    start_motion .vertical
    movss xmm0, [esp + 8]
    movss xmm1, [ecx + 6Ch]
    mulss xmm1, xmm0
    mov ecx, ONE_BITS
    movd xmm3, ecx
    mov ecx, [esp + 4]
    subss xmm3, xmm1
    xorps xmm4, xmm4
    comiss xmm4, xmm3           ; stock clamp also returns the comparison flags
    maxss xmm4, xmm3            ; second operand on equality or unordered
    shufps xmm4, xmm4, 0
    mulps xmm2, xmm4
    shufps xmm0, xmm0, 0
    load_gravity xmm3
    mulps xmm3, xmm0
    addps xmm2, xmm3
    store_xyz xmm2
    ret 8                       ; XMM7 is live in caller 0x32CAC2
.vertical:
    jmp 0x32C995
