; Patch 403: a triangle's time of impact for a sweep that only translates
; (rust/patches/src/sweep_toi.toml's `code` hook, the call of
; btContinuousConvexCollision::calcTimeOfImpact 0xB9320 in
; btTriangleConvexcastCallback::processTriangle at 0xB876D, its only direct
; caller; the game's own function stays for its virtual callers).
;
; calcTimeOfImpact (ECX the caster: +0Ch shape A, +10h shape B; stack fromA,
; toA, fromB, toB, the cast result; `ret 14h`, AL the answer) starts with
; two calculateVelocity (0x72EB0: a 3x3 inverse, getRotation, sqrt and acos
; each) and the two shapes' getAngularMotionDisc (vtable +0Ch; for the
; triangle getAabbSlow's six support calls), and integrates both
; transforms with their rotation on every round (integrateTransform
; 0x8B2D0). The character controllers sweep with the identity's basis at
; both ends, against a mesh whose world transform is mostly the identity's.
; When all four bases are the identity's bits:
; - the linear velocities are the same subtractions and products by
;   1 / 1.0 (0x72EBC..0x72F27), the angular ones +0: calculateDiffAxisAngle
;   reads the bases only, and on the identity's it gives the angle +0;
; - maxAngularProjectedVelocity, |angA| rA + |angB| rB, is then +0 or -0
;   whenever both radii are finite, and it is only ever added to a length or
;   a projection that is compared with 0 or FLT_EPSILON or divided by once
;   over FLT_EPSILON, where +0 and -0 give the same bits. Shape A's radius is
;   the game's own call, checked finite; the triangle's is finite when its
;   corners and margin are within 2^58 (its box under the identity is then
;   within 2^60: getAabbSlow, 0x8E290, getBoundingSphere 0x8E400), which is
;   checked instead of making it;
; - for a lambda in (0, 1] (every ordered lambda past the loop's exits)
;   integrateTransform leaves the identity's basis bits (angle +0, cos 0 = 1,
;   getRotation (0, 0, 0, 1), setRotation's rows with +0 w) and the origin
;   from + v * lambda (0x8B2D9..0x8B346), done here with the same operations.
;   A NaN lambda never gets there: it is past patch 404's fractions.
; Everything else is the game's function, operation for operation, in its
; frame: the same closest points (0xB8900) on the same transforms, the same
; result. The result's debug drawer (+0B4h) is 0 here (processTriangle sets
; it, 0xB875D), so its drawing is left out. Any other input (a basis not the
; identity's, a shape B not a btTriangleShape within the bound, a drawer, a
; cast result or a callback of another class, a radius of shape A that is
; not finite) goes to the game's function.
;
; Patch 404: no rounds past a fraction nobody takes. processTriangle (its
; callback in EDI) reports a hit only under its hitFraction (+0D0h, 0xB87C2),
; and both BridgeTriangleConvexcastCallbacks (0x9E4820, 0x9E4830: the only
; classes with this processTriangle) hand it on only at or under their result
; callback's closest fraction (+0E0h, then +4; 0xA2A6C, 0xA2B5C), which
; nothing changes while calcTimeOfImpact runs. Lambda starts at +0 and only
; grows (a NaN stays NaN), and a hit's fraction is the last lambda; so once
; lambda is not under hitFraction, or is over the closest, nothing this call
; answers is reported, and it answers no hit at once. When the fractions do
; not allow even +0, it makes no closest points at all, for any basis.
; What else the rounds would do is not seen: the cast result's DebugDraw and
; reportFailure are rets (0x9E47D8, checked), the cast result and the simplex
; solver are processTriangle's own, and of the solver the next call reads
; only bits 4 to 15 of its used-vertices word (0xB8696), which every reader
; carries through (0xD11F2, 0xD288C, ...) or drops (0xD2B50's AL alone is
; read, 0xD1942).
; check_sweep_toi_026g.py runs processTriangle in both exes.
bits 32

TOI             equ 0xB9320     ; btContinuousConvexCollision::calcTimeOfImpact
SQRT            equ 0x38960     ; vostok::math::sqrt: fsqrt of the float argument
CLOSEST_POINTS  equ 0xB8900     ; computeClosestPoints(this, collector): EDI transform A, ESI transform B
TRIANGLE_VTABLE equ 0x9E4254    ; btTriangleShape
COLLECTOR       equ 0x9E4E8C    ; btPointCollector's vtable
CAST_RESULT     equ 0x9E47D8    ; btConvexCast::CastResult's vtable: DebugDraw, drawCoordSystem, reportFailure are rets
MESH_BRIDGE     equ 0x9E4820    ; BridgeTriangleConvexcastCallback (objectQuerySingle's mesh branch)
CONCAVE_BRIDGE  equ 0x9E4830    ; BridgeTriangleConvexcastCallback (its other concave shapes)
ONE             equ 0xA70884    ; 1.0
DISTANCE        equ 0xA2D990    ; 1e18, a point collector's first distance
EPSILON         equ 0xA2DA0C    ; FLT_EPSILON
BAND            equ 0x91A8F0    ; 0.001, the contact band

section .rodata align=16
identity:   dd 1.0, 0.0, 0.0, 0.0   ; a basis as setRotation writes it, w +0
            dd 0.0, 1.0, 0.0, 0.0
            dd 0.0, 0.0, 1.0, 0.0
magnitude:  times 4 dd 0x7FFFFFFF
bound:      times 4 dd 0x5C800000   ; 2^58

section .text

; xmm0 &= the lanes where the rows of the basis at %1 have the identity's bits
%macro IDENTITY_LANES 1
    movdqu xmm1, [%1]
    movdqu xmm2, [%1+10h]
    movdqu xmm3, [%1+20h]
    pcmpeqd xmm1, [identity]
    pcmpeqd xmm2, [identity+10h]
    pcmpeqd xmm3, [identity+20h]
    pand xmm0, xmm1
    pand xmm0, xmm2
    pand xmm0, xmm3
%endmacro

; xmm0 |= the lanes of %1 whose magnitude is over the bound (NaN and infinity too)
%macro OVER_BOUND 1
    pand %1, xmm4
    pcmpgtd %1, xmm5
    por xmm0, %1
%endmacro

; The linear velocity (to %1, from %2) into the frame at %3, as calculateVelocity
; 0x72EBC..0x72F27 with the time step 1.0
%macro VELOCITY 3
    movss xmm0, [%1+30h]
    subss xmm0, [%2+30h]
    movss xmm1, [ONE]
    movss xmm2, [%1+34h]
    subss xmm2, [%2+34h]
    movss xmm3, [%1+38h]
    subss xmm3, [%2+38h]
    mulss xmm0, xmm1
    movss [esp+%3], xmm0
    movaps xmm0, xmm1
    mulss xmm0, xmm2
    movss [esp+%3+4], xmm0
    mulss xmm1, xmm3
    movss [esp+%3+8], xmm1
    mov dword [esp+%3+0Ch], 0
%endmacro

; integrateTransform of the transform at %1 by the velocity at frame %2 to
; lambda (xmm1, in (0, 1]) into frame %3: the identity's rows, the origin as
; 0x8B2D9..0x8B346
%macro TRANSLATED 3
    movss xmm0, [esp+%2]
    movss xmm2, [esp+%2+4]
    movss xmm3, [esp+%2+8]
    mulss xmm0, xmm1
    mulss xmm2, xmm1
    mulss xmm3, xmm1
    movss xmm4, [%1+30h]
    addss xmm4, xmm0
    movss xmm5, [%1+34h]
    addss xmm5, xmm2
    movss xmm6, [%1+38h]
    addss xmm6, xmm3
    movaps xmm0, [identity]
    movaps [esp+%3], xmm0
    movaps xmm0, [identity+10h]
    movaps [esp+%3+10h], xmm0
    movaps xmm0, [identity+20h]
    movaps [esp+%3+20h], xmm0
    movss [esp+%3+30h], xmm4
    movss [esp+%3+34h], xmm5
    movss [esp+%3+38h], xmm6
    mov dword [esp+%3+3Ch], 0
%endmacro

global sweep_toi
sweep_toi:                          ; called from 0xB876D as calcTimeOfImpact
    mov eax, [esp+14h]              ; the cast result
    cmp dword [eax+0B4h], 0         ; its debug drawer
    jne .stock
    cmp dword [eax], CAST_RESULT
    jne .stock
    mov eax, [edi]                  ; processTriangle's callback
    cmp eax, MESH_BRIDGE
    je .bridge
    cmp eax, CONCAVE_BRIDGE
    jne .stock
.bridge:
    xorps xmm1, xmm1                ; lambda's start: a hit here would be at +0
    movss xmm0, [edi+0D0h]
    comiss xmm0, xmm1
    jbe .refused                    ; not under hitFraction
    mov eax, [edi+0E0h]
    movss xmm0, [eax+4]
    comiss xmm0, xmm1
    jb .refused                     ; over the closest
    pcmpeqd xmm0, xmm0
    mov eax, [esp+4]
    IDENTITY_LANES eax              ; fromA
    mov eax, [esp+8]
    IDENTITY_LANES eax              ; toA
    mov eax, [esp+0Ch]
    IDENTITY_LANES eax              ; fromB
    mov eax, [esp+10h]
    IDENTITY_LANES eax              ; toB
    movmskps eax, xmm0
    and eax, 7
    cmp eax, 7
    jne .stock
    mov eax, [ecx+10h]              ; shape B
    cmp dword [eax], TRIANGLE_VTABLE
    jne .stock
    movdqa xmm4, [magnitude]
    movdqa xmm5, [bound]
    pxor xmm0, xmm0
    movups xmm1, [eax+50h]          ; the corners (w not read)
    OVER_BOUND xmm1
    movups xmm1, [eax+60h]
    OVER_BOUND xmm1
    movups xmm1, [eax+70h]
    OVER_BOUND xmm1
    movss xmm1, [eax+30h]           ; the margin (getMargin 0x74190)
    OVER_BOUND xmm1
    movmskps eax, xmm0
    test eax, 7
    jnz .stock

    push ebp                        ; the game's frame (0xB9320)
    mov ebp, esp
    and esp, -16
    sub esp, 1B4h
    push ebx
    push esi
    push edi
    mov ebx, ecx
    mov [esp+3Ch], ebx
    mov ecx, [ebx+0Ch]              ; shape A's getAngularMotionDisc (0xB9375)
    mov edx, [ecx]
    mov eax, [edx+0Ch]
    call eax
    fstp dword [esp+0Ch]
    mov eax, [esp+0Ch]
    and eax, 7FFFFFFFh
    cmp eax, 7F800000h
    jae .unwind                     ; the game's angular term would be NaN
    mov edi, [ebp+8]                ; fromA, as the game keeps it (0xB9334)
    mov eax, [ebp+0Ch]
    VELOCITY eax, edi, 80h          ; linVelA
    mov esi, [ebp+10h]
    mov eax, [ebp+14h]
    VELOCITY eax, esi, 0A0h         ; linVelB
    xorps xmm0, xmm0
    movaps [esp+50h], xmm0          ; angVelA
    movaps [esp+0B0h], xmm0         ; angVelB
    mov dword [esp+18h], 0          ; maxAngularProjectedVelocity

    movss xmm0, [esp+0A0h]          ; relLinVel and its length (0xB942D..0xB94B7)
    subss xmm0, [esp+80h]
    movss xmm2, [esp+0A8h]
    subss xmm2, [esp+88h]
    movss xmm1, [esp+0A4h]
    subss xmm1, [esp+84h]
    movaps xmm3, xmm0
    mulss xmm3, xmm0
    movss [esp+20h], xmm0
    movaps xmm0, xmm2
    mulss xmm0, xmm2
    addss xmm3, xmm0
    movaps xmm0, xmm1
    mulss xmm0, xmm1
    addss xmm3, xmm0
    movss [esp+24h], xmm1
    movss [esp+28h], xmm2
    push ecx
    movss [esp], xmm3
    call SQRT
    fadd dword [esp+1Ch]
    fldz
    add esp, 4
    fxch st1
    fucomip st0, st1
    fstp st0
    lahf
    test ah, 44h
    jnp .false

    xorps xmm0, xmm0                ; the closest points at the start (0xB94BD..0xB95A2)
    mov esi, [ebp+10h]
    lea ecx, [esp+0C0h]
    push ecx
    movss [esp+14h], xmm0           ; lambda
    movss [esp+20h], xmm0           ; lastLambda
    movss xmm0, [DISTANCE]
    push ebx
    mov dword [esp+1Ch], 0          ; numIter
    mov dword [esp+0C8h], COLLECTOR
    movss [esp+0F8h], xmm0
    mov byte [esp+0FCh], 0
    call CLOSEST_POINTS
    cmp byte [esp+0F4h], 0
    movdqa xmm0, [esp+0E0h]
    movdqa [esp+70h], xmm0          ; c
    je .false
    movdqa xmm0, [esp+0D0h]
    movss xmm2, [esp+0D0h]
    mulss xmm2, [esp+20h]
    mov ebx, [ebp+18h]              ; the result from here on
    movss xmm1, [ebx+0B8h]
    addss xmm1, [esp+0F0h]          ; dist
    movdqa [esp+40h], xmm0          ; n
    movss xmm0, [esp+0D4h]
    mulss xmm0, [esp+24h]
    addss xmm0, xmm2
    movss xmm2, [esp+0D8h]
    mulss xmm2, [esp+28h]
    addss xmm0, xmm2
    addss xmm0, [esp+18h]
    movss xmm2, [EPSILON]
    comiss xmm2, xmm0
    movss [esp+0Ch], xmm1
    jae .false
    comiss xmm1, [BAND]
    jbe .hit

.advance:                           ; 0xB95B0, the drawer's part left out
    movss xmm2, [ONE]
    movss xmm0, [esp+44h]
    mulss xmm0, [esp+24h]
    movss xmm3, [esp+40h]
    mulss xmm3, [esp+20h]
    addss xmm0, xmm3
    movss xmm3, [esp+28h]
    mulss xmm3, [esp+48h]
    addss xmm0, xmm3
    addss xmm0, [esp+18h]
    movss xmm3, [EPSILON]
    comiss xmm3, xmm0
    jae .false
    divss xmm1, xmm0
    addss xmm1, [esp+10h]
    comiss xmm1, xmm2
    movss [esp+10h], xmm1           ; lambda
    ja .false
    xorps xmm0, xmm0
    comiss xmm0, xmm1
    ja .false
    movss xmm0, [esp+1Ch]
    comiss xmm0, xmm1
    jae .false
    mov eax, [esp]                  ; the callback (processTriangle's EDI, saved)
    movss xmm0, [eax+0D0h]
    comiss xmm0, xmm1
    jbe .false                      ; not under hitFraction: processTriangle would not report it
    mov eax, [eax+0E0h]
    movss xmm0, [eax+4]
    comiss xmm0, xmm1
    jb .false                       ; over the closest: the bridge would not hand it on
    movss [esp+1Ch], xmm1           ; lastLambda (0xB96AA)
    mov eax, [ebp+8]
    TRANSLATED eax, 80h, 140h       ; interpolatedTransA
    mov eax, [ebp+10h]
    TRANSLATED eax, 0A0h, 180h      ; interpolatedTransB
                                    ; result.DebugDraw(lambda), the closest points at lambda (0xB972C..0xB97D8)
    mov eax, [ebx]
    fld dword [esp+10h]
    mov edx, [eax]
    push ecx
    mov ecx, ebx
    fstp dword [esp]
    call edx
    mov ecx, [esp+3Ch]
    movss xmm0, [DISTANCE]
    lea eax, [esp+100h]
    push eax
    push ecx
    lea esi, [esp+188h]
    lea edi, [esp+148h]
    mov dword [esp+108h], COLLECTOR
    movss [esp+138h], xmm0
    mov byte [esp+13Ch], 0
    call CLOSEST_POINTS
    cmp byte [esp+134h], 0
    mov eax, [esp+14h]
    je .no_points
    movdqa xmm0, [esp+120h]
    movss xmm1, [ebx+0B8h]
    addss xmm1, [esp+130h]
    inc eax
    cmp eax, 40h
    movdqa [esp+70h], xmm0
    movdqa xmm0, [esp+110h]
    movss [esp+0Ch], xmm1
    movdqa [esp+40h], xmm0
    mov [esp+14h], eax
    jg .too_many
    comiss xmm1, [BAND]
    ja .advance

.hit:                               ; 0xB97DE
    movss xmm0, [esp+10h]
    movss [ebx+0B0h], xmm0
    movq xmm0, [esp+40h]
    movq [ebx+90h], xmm0
    movq xmm0, [esp+48h]
    movq [ebx+98h], xmm0
    movq xmm0, [esp+70h]
    movq [ebx+0A0h], xmm0
    movq xmm0, [esp+78h]
    movq [ebx+0A8h], xmm0
    mov al, 1
    pop edi
    pop esi
    pop ebx
    mov esp, ebp
    pop ebp
    ret 14h

.too_many:                          ; 0xB982F: reportFailure(-2, numIter)
    mov edx, [ebx]
    push eax
    mov eax, [edx+8]
    push -2
    mov ecx, ebx
    call eax
.false:                             ; 0xB983B
    xor al, al
    pop edi
    pop esi
    pop ebx
    mov esp, ebp
    pop ebp
    ret 14h

.no_points:                         ; 0xB9846: reportFailure(-1, numIter)
    mov edx, [ebx]
    mov edx, [edx+8]
    push eax
    push -1
    mov ecx, ebx
    call edx
    xor al, al
    pop edi
    pop esi
    pop ebx
    mov esp, ebp
    pop ebp
    ret 14h

.unwind:                            ; back to the entry's registers and stack
    mov ecx, ebx
    pop edi
    pop esi
    pop ebx
    mov esp, ebp
    pop ebp
.stock:
    jmp TOI

.refused:                           ; no answer of this call would be reported
    xor al, al
    ret 14h
