; Patch 299: a quaternion from Euler angles with its six sines and cosines in
; one pass, the same floats (rust/patches/src/animation_math.toml's `code`
; hook; patch 136's sines and cosines, done here two angles at a time).
;
; quaternion::quaternion(float3 angles) (0xED2E0; ESI the out quaternion,
; the three angles on the stack, `ret 0Ch`; from mix_rotations 0x3B1CCE for
; every animation that reaches every bone of every pose, the mixer
; 0x39F860 and process_event) halves the angles on the x87 (each stored as
; a float in its argument's place), then calls vostok::math::sin and cos
; (0x38FF0, 0x39000: fld, fsin or fcos) for each half, x first, each result
; stored as a float at once, and combines the six floats with SSE from
; 0xED364 (where ST0 is the last cosine, stored there).
;
; Here the halving is the game's own instructions, and each sine and cosine
; is what patch 136's `vostok::trig` gives (srp-026g/crates/engine-math/src/trig.rs:
; the float the x87's result rounds to, when that is sure), computed for two
; angles at a time in the lanes of SSE2 doubles, one reduction an angle for
; both its sine and its cosine:
;   |x| NaN or above 64: the game's own function;
;   |x| under 2^-20: the sine x, the cosine 1;
;   else k = round(x 2/pi) ((x 2/pi + 1.5 2^52) - 1.5 2^52), r = (x - k pio2_1)
;   - k pio2_1t; fdlibm's kernels sin(r) = r + r^3 (S1 + z (S2 + z (S3 + z (S4
;   + z (S5 + z S6))))) and cos(r) = 1 - (z/2 - z^2 (C1 + z (C2 + ... C6))),
;   z = r^2, each operation the crate's in its order; the sine's quarter k & 3,
;   the cosine's (k + 1) & 3 picks sin(r), cos(r), -sin(r), -cos(r); refused
;   (the game's own function) when k is not 0 and the value is under 1/32, or
;   when its 29 bits under a float's mantissa are within 2^18 of their
;   midpoint; else the value rounded to a float.
; A lane's operations are the scalar ones (the same rounding, the MXCSR's
; mode), so each value is the crate's bit for bit. The game's functions are
; called for the refused ones through the engine library, in the game's
; order. Then 0xED364 with the last cosine in ST0, the five others in the
; game's places. check_quaternion_angles_026g.py runs both on the same
; angles; quaternion_angles_test (tests/) compares every float's sine and
; cosine here with the x87's.
bits 32
section .text

extern engine_sin
extern engine_cos

%define COMBINE     0xED364     ; quaternion(float3) after its last cos call
%define HALF        0x927A44    ; 0.5f
%define LARGE_BITS  0x42800000  ; 64.0f
%define SMALL_BITS  0x35800000  ; 2^-20

; the values function's frame: ESP its scratch, EBX the halves, ESI the values
%define KS          esp         ; sin(r), two lanes
%define KC          esp + 10h   ; cos(r)
%define KK          esp + 20h   ; k, two dwords
%define LANES       esp + 28h   ; the angles as doubles for the two lanes
%define REFUSED     dword [esp + 38h]   ; bit i: value i the game's
%define KIND        esp + 3Ch   ; per angle: 0 the game's, 1 small, 2 reduced (bytes)
%define SCRATCH     40h

; the two lanes' reduction and both kernels: LANES (two doubles) -> KS, KC, KK
%macro kernels 0
    movupd xmm0, [LANES]
    movupd xmm1, [rel_frac_2_pi]
    mulpd xmm1, xmm0
    movupd xmm2, [rel_round]
    addpd xmm1, xmm2
    subpd xmm1, xmm2            ; kd
    cvttpd2dq xmm2, xmm1
    movq [KK], xmm2             ; k
    movupd xmm2, [rel_pio2_1]
    mulpd xmm2, xmm1
    subpd xmm0, xmm2
    movupd xmm2, [rel_pio2_1t]
    mulpd xmm2, xmm1
    subpd xmm0, xmm2            ; r
    movapd xmm1, xmm0
    mulpd xmm1, xmm0            ; z = r r
    movapd xmm2, xmm1
    mulpd xmm2, xmm0            ; v = z r
    movupd xmm3, [rel_s6]       ; sin: S2 + z (S3 + z (S4 + z (S5 + z S6)))
    mulpd xmm3, xmm1
    movupd xmm4, [rel_s5]
    addpd xmm3, xmm4
    mulpd xmm3, xmm1
    movupd xmm4, [rel_s4]
    addpd xmm3, xmm4
    mulpd xmm3, xmm1
    movupd xmm4, [rel_s3]
    addpd xmm3, xmm4
    mulpd xmm3, xmm1
    movupd xmm4, [rel_s2]
    addpd xmm3, xmm4            ; p
    mulpd xmm3, xmm1            ; z p
    movupd xmm4, [rel_s1]
    addpd xmm3, xmm4
    mulpd xmm3, xmm2            ; v (S1 + z p)
    addpd xmm3, xmm0            ; r + ...
    movupd [KS], xmm3
    movupd xmm3, [rel_c6]       ; cos: z (C1 + z (C2 + z (C3 + z (C4 + z (C5 + z C6)))))
    mulpd xmm3, xmm1
    movupd xmm4, [rel_c5]
    addpd xmm3, xmm4
    mulpd xmm3, xmm1
    movupd xmm4, [rel_c4]
    addpd xmm3, xmm4
    mulpd xmm3, xmm1
    movupd xmm4, [rel_c3]
    addpd xmm3, xmm4
    mulpd xmm3, xmm1
    movupd xmm4, [rel_c2]
    addpd xmm3, xmm4
    mulpd xmm3, xmm1
    movupd xmm4, [rel_c1]
    addpd xmm3, xmm4
    mulpd xmm3, xmm1            ; p
    mulpd xmm3, xmm1            ; z p
    movupd xmm4, [rel_half]
    mulpd xmm4, xmm1            ; z / 2
    subpd xmm4, xmm3
    movupd xmm3, [rel_one]
    subpd xmm3, xmm4            ; 1 - (z/2 - z p)
    movupd [KC], xmm3
%endmacro

; angle %1's kind into KIND + %2 and, when reduced, its double into lane %3
%macro classify 3
    mov eax, [%1]
    and eax, 7FFFFFFFh
    mov byte [KIND + %2], 0
    cmp eax, LARGE_BITS
    ja %%done                   ; NaN, infinite or above 64
    mov byte [KIND + %2], 1
    cmp eax, SMALL_BITS
    jb %%done
    mov byte [KIND + %2], 2
    cvtss2sd xmm0, [%1]
    movsd [LANES + 8 * %3], xmm0
%%done:
%endmacro

; value: lane %1's sin (%2 = 0) or cos (%2 = 1) of angle %3 (KIND index %4)
; into the float at %5, else bit %6 of REFUSED
%macro value 6
    movzx eax, byte [KIND + %4]
    test eax, eax
    jz %%refused
    cmp eax, 1
    jne %%reduced
%if %2 == 0
    mov eax, [%3]               ; small: the sine is x
%else
    mov eax, 3F800000h          ; and the cosine 1
%endif
    mov [%5], eax
    jmp %%done
%%reduced:
    mov ecx, [KK + 4 * %1]
%if %2
    lea edx, [ecx + 1]
%else
    mov edx, ecx
%endif
    and edx, 3
    movsd xmm0, [KS + 8 * %1]
    test edx, 1
    jz %%picked
    movsd xmm0, [KC + 8 * %1]
%%picked:
    test edx, 2
    jz %%signed
    movsd xmm1, [rel_sign]
    xorpd xmm0, xmm1
%%signed:
    test ecx, ecx
    jz %%near
    movsd xmm1, [rel_abs]
    andpd xmm1, xmm0
    comisd xmm1, [rel_near_zero]
    jb %%refused                ; k not 0, under 1/32
%%near:
    movd eax, xmm0              ; the low 29 bits under a float's mantissa
    and eax, 1FFFFFFFh
    sub eax, 10000000h
    cdq
    xor eax, edx
    sub eax, edx
    cmp eax, 40000h
    jbe %%refused               ; within 2^18 of the midpoint
    cvtsd2ss xmm0, xmm0
    movss [%5], xmm0
    jmp %%done
%%refused:
    or REFUSED, 1 << %6
%%done:
%endmacro


; float sin_cos[6] of three halves (x, y, z): sin x, cos x, sin y, cos y, sin z, cos z,
; patch 136's floats; EAX the mask of those left to the game's functions (bit i: value i)
global quaternion_angles_values
quaternion_angles_values:       ; cdecl (const float *halves, float *values)
    push ebx
    push esi
    mov ebx, [esp + 0Ch]
    mov esi, [esp + 10h]
    sub esp, SCRATCH
    mov REFUSED, 0
    movupd xmm0, [rel_one]      ; a lane not reduced computes on 1
    movupd [LANES], xmm0
    classify ebx, 0, 0
    classify ebx + 4, 1, 1
    kernels
    value 0, 0, ebx, 0, esi, 0
    value 0, 1, ebx, 0, esi + 4, 1
    value 1, 0, ebx + 4, 1, esi + 8, 2
    value 1, 1, ebx + 4, 1, esi + 0Ch, 3
    movupd xmm0, [rel_one]
    movupd [LANES], xmm0
    classify ebx + 8, 2, 0
    kernels
    value 0, 0, ebx + 8, 2, esi + 10h, 4
    value 0, 1, ebx + 8, 2, esi + 14h, 5
    mov eax, REFUSED
    add esp, SCRATCH
    pop esi
    pop ebx
    ret

; the game's function %1 on angle %2 into %3 when bit %4 of EBX is set
%macro game 4
    test ebx, 1 << %4
    jz %%done
    push dword [%2]
    call %1
    add esp, 4
    fstp dword [%3]
%%done:
%endmacro

; the game's frame (ESP after its prologue, then 18h of ours: the six values)
%define VALUES      esp
%define GAME(o)     esp + 18h + o

global quaternion_half_angles
quaternion_half_angles:         ; the jump from 0xED2E0, the stack as at its entry
    sub esp, 18h                ; the game's halves, its own instructions
    fld dword [esp + 1Ch]
    push ecx
    fld dword [HALF]
    fmul st1, st0
    fxch st1
    fst dword [esp + 20h]
    fld dword [esp + 24h]
    fmul st0, st2
    fstp dword [esp + 24h]
    fld dword [esp + 28h]
    fmulp st2, st0
    fxch st1
    fstp dword [esp + 28h]
    fstp dword [esp]
    push ebx
    sub esp, 18h
    lea eax, [GAME(4 + 20h)]    ; the halves (past the pushed EBX)
    push esp                    ; the values
    push eax
    call quaternion_angles_values
    add esp, 8
    mov ebx, eax
    game engine_sin, GAME(4 + 20h), VALUES, 0       ; refused ones: the game's, in its order
    game engine_cos, GAME(4 + 20h), VALUES + 4, 1
    game engine_sin, GAME(4 + 24h), VALUES + 8, 2
    game engine_cos, GAME(4 + 24h), VALUES + 0Ch, 3
    game engine_sin, GAME(4 + 28h), VALUES + 10h, 4
    game engine_cos, GAME(4 + 28h), VALUES + 14h, 5
    mov eax, [VALUES]           ; into the game's places
    mov [GAME(4 + 0Ch)], eax    ; sin x
    mov eax, [VALUES + 4]
    mov [GAME(4 + 10h)], eax    ; cos x
    mov eax, [VALUES + 8]
    mov [GAME(4 + 4)], eax      ; sin y
    mov eax, [VALUES + 0Ch]
    mov [GAME(4 + 8)], eax      ; cos y
    mov eax, [VALUES + 10h]
    mov [GAME(4 + 14h)], eax    ; sin z
    fld dword [VALUES + 14h]    ; cos z in ST0, as the game's call leaves it
    add esp, 18h
    pop ebx
    jmp COMBINE

section .rodata
align 16
rel_frac_2_pi:  dq 0x3FE45F306DC9C883, 0x3FE45F306DC9C883  ; 0.6366197723675814
rel_round:      dq 0x4338000000000000, 0x4338000000000000  ; 6755399441055744.0
rel_pio2_1:     dq 0x3FF921FB54400000, 0x3FF921FB54400000  ; 1.5707963267341256
rel_pio2_1t:    dq 0x3DD0B4611A626331, 0x3DD0B4611A626331  ; 6.077100506506192e-11
rel_s1:         dq 0xBFC5555555555549, 0xBFC5555555555549  ; -0.16666666666666632
rel_s2:         dq 0x3F8111111110F8A6, 0x3F8111111110F8A6  ; 0.00833333333332249
rel_s3:         dq 0xBF2A01A019C161D5, 0xBF2A01A019C161D5  ; -0.0001984126982985795
rel_s4:         dq 0x3EC71DE357B1FE7D, 0x3EC71DE357B1FE7D  ; 2.7557313707070068e-06
rel_s5:         dq 0xBE5AE5E68A2B9CEB, 0xBE5AE5E68A2B9CEB  ; -2.5050760253406863e-08
rel_s6:         dq 0x3DE5D93A5ACFD57C, 0x3DE5D93A5ACFD57C  ; 1.58969099521155e-10
rel_c1:         dq 0x3FA555555555554C, 0x3FA555555555554C  ; 0.0416666666666666
rel_c2:         dq 0xBF56C16C16C15177, 0xBF56C16C16C15177  ; -0.001388888888887411
rel_c3:         dq 0x3EFA01A019CB1590, 0x3EFA01A019CB1590  ; 2.480158728947673e-05
rel_c4:         dq 0xBE927E4F809C52AD, 0xBE927E4F809C52AD  ; -2.7557314351390663e-07
rel_c5:         dq 0x3E21EE9EBDB4B1C4, 0x3E21EE9EBDB4B1C4  ; 2.087572321298175e-09
rel_c6:         dq 0xBDA8FAE9BE8838D4, 0xBDA8FAE9BE8838D4  ; -1.1359647557788195e-11
rel_half:       dq 0x3FE0000000000000, 0x3FE0000000000000
rel_one:        dq 0x3FF0000000000000, 0x3FF0000000000000
rel_sign:       dq 0x8000000000000000
rel_abs:        dq 0x7FFFFFFFFFFFFFFF
rel_near_zero:  dq 0x3FA0000000000000
