; Patch 401: a capsule's support point without the integer division and the
; x87 chain, the same floats (rust/patches/src/capsule_support.toml's `code`
; hook).
;
; btConvexShape::localGetSupportVertexWithoutMarginNonVirtual (0x8D680; ECX
; the shape, the result and the direction on the stack, ret 8) switches on the
; shape's type; a capsule (10) comes to 0x8D9BB. GJK's support (0xD70C6,
; 0xD70DB), the support with margin (0x8DE8C) and gjkepa2's MinkowskiDiff (the
; pointer stored at 0xD6267) all call the function's start. The branch takes
; the radius from the dimensions (+20h) at (up + 2) % 3 by `idiv` (0x8D9D8),
; the half height at up (+40h); lenSqr = (x*x + z*z) + y*y in SSE; under
; 0.0001 the direction is (1, 0, 0), else it is made unit in the x87
; (0x8DA76: vostok::math::sqrt 0x38960's fsqrt, fld1 / fdivrp, three fmul each
; stored to a float and read back). The two ends and their dots follow from
; 0x8DAC1, in SSE.
;
; Here the index comes from a table (up is 0, 1 or 2) and the direction is
; made unit by sqrtss, divss and three mulss. The engine's threads run the x87
; at 24-bit precision, round to nearest (control word 0x007F): fsqrt, fdivr
; and fmul round to a float as they are made, and give the SSE's float
; wherever the operation's inputs and result are normal floats. The two
; differ only below 2^-126: the x87 keeps such a value, the SSE (MXCSR
; 0x9FC0) reads a denormal input as 0 and flushes a result there to 0. So
; this path takes only a finite lenSqr (an infinite or NaN one goes to the
; game's code), at least 0.0001: its root is in [0.01, 2^64], the root's
; reciprocal in [2^-64, 100]; and only components that are 0 or at least
; 2^-60 in size (any other goes to the game's code): each product is 0 (an
; exact zero of the component's sign, as the x87's) or at least 2^-124 in
; size. No input, intermediate or result is below 2^-126 or above the float
; range, so each is the x87's bits, and with no NaN the operands' order in a
; product does not change it.
;
; Leaves what the game's branch leaves at 0x8DAC1: XMM7, XMM6, XMM5 the unit
; direction (their upper lanes 0), XMM1 the radius, XMM0 0, EDI the up axis,
; [esp+0Ch] the best dot to beat, [esp+10h] the half height, [esp+30h..38h]
; the support 0; ECX 3 and EDX the radius's index, as the division leaves
; them. The game's code from 0x8D9C3 for the rest, after the two instructions
; the jump replaced: it writes every register and local it reads before
; reading it. check_capsule_support_026g.py runs both functions on the same
; capsules and directions.
bits 32
section .text

%define GAME        0x8D9C3     ; the branch past mov eax,[ebp+0Ch] / movss xmm3,[eax+4]
%define ENDS        0x8DAC1     ; the branch's two ends and their dots
%define NEAR_ZERO   0xA2D840    ; 0.0001f
%define ONE         0xA70884    ; 1.0f
%define FIRST_DOT   0xA2D7D8    ; -1e18f, the best dot to beat
%define SMALLEST    0x21800000  ; 2^-60

; the component at %1 is 0 or at least 2^-60 in size, else the game's code
%macro sized 1
    mov ecx, %1
    lea ecx, [ecx + ecx - 1]    ; its size doubled (the sign shifted out), less one: 0 wraps to the top
    cmp ecx, 2 * SMALLEST - 1
    jb .game
%endmacro

global capsule_support
capsule_support:                ; the jump from 0x8D9BB: ESI the shape, EBP the frame
    mov eax, [ebp + 0Ch]        ; the direction
    movss xmm2, [eax]
    movss xmm3, [eax + 4]
    movss xmm4, [eax + 8]
    movaps xmm5, xmm4
    mulss xmm5, xmm4
    movaps xmm6, xmm2
    mulss xmm6, xmm2
    movaps xmm7, xmm3
    mulss xmm7, xmm3
    addss xmm6, xmm5
    addss xmm6, xmm7            ; lenSqr = (x*x + z*z) + y*y, as 0x8DA15..0x8DA33
    movss xmm7, [NEAR_ZERO]
    comiss xmm7, xmm6
    ja .unit_x                  ; under 0.0001: (1, 0, 0), as 0x8DA66
    movd ecx, xmm6
    cmp ecx, 0x7F800000
    jae .game                   ; infinite or NaN
    sized [eax]
    sized [eax + 4]
    sized [eax + 8]
    sqrtss xmm6, xmm6           ; the root, as fsqrt
    movss xmm7, [ONE]
    divss xmm7, xmm6            ; 1 / root, as fld1 / fdivrp
    mulss xmm2, xmm7            ; x * (1 / root), as fld / fmul / fstp
    mulss xmm3, xmm7            ; y * (1 / root)
    mulss xmm7, xmm4            ; (1 / root) * z, as fmul dword / fstp
    movaps xmm5, xmm7
    movaps xmm6, xmm3
    movaps xmm7, xmm2
    jmp .ends
.unit_x:
    movss xmm7, [ONE]
    xorps xmm6, xmm6
    xorps xmm5, xmm5
.ends:
    mov edi, [esi + 40h]        ; the up axis
    movzx edx, byte [next_axis + edi]
    movss xmm1, [esi + edx*4 + 20h]     ; the radius
    mov ecx, [esi + edi*4 + 20h]
    mov [esp + 10h], ecx        ; the half height
    mov ecx, [FIRST_DOT]
    mov [esp + 0Ch], ecx
    xorps xmm0, xmm0
    movss [esp + 30h], xmm0     ; the support so far
    movss [esp + 34h], xmm0
    movss [esp + 38h], xmm0
    mov ecx, 3
    jmp ENDS
.game:
    mov eax, [ebp + 0Ch]        ; the two instructions the jump replaced
    movss xmm3, [eax + 4]
    jmp GAME

section .rodata
next_axis: db 2, 0, 1           ; (up + 2) % 3
