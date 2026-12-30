; Patch 296. A track in the loaded animation is always nine {count, offset}
; headers. Keep this layout for the player, hit models, IK and clip users.
; The routines here only borrow a track while preparing or sampling it.
bits 32
section .text

extern engine_bake_time_channel
extern engine_evaluate_frame

; The size pass and the channel builder use the same domain count.
; EDI points to a source {n, (knot, value)[n]}. Count the final knot
; plus the gaps j=3..n-2 that don't take the ja at 0x3B32B2. This
; includes a gap equal to the threshold and an unordered comparison.
; Only the gaps are subtracted, never the values between them.
global animation_count_domains
animation_count_domains:       ; 0x3B3050
    mov ecx, [edi]
    xor eax, eax
    movss xmm0, [0x91A764]
    sub ecx, 5
    jne .other
    movss xmm1, [edi + 24h]     ; most source channels have five knots
    subss xmm1, [edi + 1Ch]
    comiss xmm0, xmm1
    setbe al
.end:
    inc eax                     ; the terminal knot
    ret
.other:
    jb .end                     ; fewer than five knots
    inc ecx                     ; n - 4 gaps
    lea edx, [edi + 1Ch]
    cmp ecx, 4
    jb .tail
    shufps xmm0, xmm0, 0
    pxor xmm3, xmm3
.four:
    movups xmm1, [edx + 8]
    movups xmm2, [edx + 18h]
    shufps xmm1, xmm2, 88h      ; k1 k2 k3 k4
    movups xmm2, [edx]
    movups xmm4, [edx + 10h]
    shufps xmm2, xmm4, 88h      ; k0 k1 k2 k3
    subps xmm1, xmm2
    cmpnltps xmm1, xmm0
    psubd xmm3, xmm1
    add edx, 20h
    sub ecx, 4
    cmp ecx, 4
    jae .four
    pshufd xmm2, xmm3, 4Eh
    paddd xmm3, xmm2
    pshufd xmm2, xmm3, 55h
    paddd xmm3, xmm2
    movd eax, xmm3
.tail:
    test ecx, ecx
    jz .end
.one:
    movss xmm1, [edx + 8]
    subss xmm1, [edx]
    comiss xmm0, xmm1
    ja .skip
    inc eax
.skip:
    add edx, 8
    dec ecx
    jnz .one
    jmp .end

; One bone of cubic_spline_skeleton_animation, from 0x3B503A. ESI the
; animation, ECX this bone's byte offset in the track table, EBP the next
; place for data. [esp+0Ch] points to nine source slots of eight bytes.
;
; The channel builder (0x3B3250) calls domains_count and writes its result
; in the header at 0x3B3266. Advance by exactly that many float4s and
; floats. This saves both further walks of the source knots (0x3B3230
; for the next channel and 0x3B5057 for the next bone). Allocation uses
; the same counter. The engine writes coefficients, knots and events.
global animation_bake_track
animation_bake_track:
    mov edi, [esp + 0Ch]
    add ecx, esi
    add ecx, [esi + 14h]
    push esi
    mov esi, ecx
    xor ebx, ebx
.channel:
    push ebp
    push esi
    push dword [edi + ebx*8]
    call engine_bake_time_channel
    add esp, 0Ch
    mov eax, [esi]
    lea eax, [eax + eax*4]
    lea ebp, [ebp + eax*4]
    add esi, 8
    inc ebx
    cmp ebx, 9
    jb .channel
    pop esi
    mov [esp + 10h], ebp
    mov eax, [esp + 18h]
    jmp 0x3B5075                ; advance both tables, then the next bone or events

; Sample a bone's six or nine channels with initial domains zero.
; EAX = private output, ECX = borrowed track, EDX = 6 or 9, XMM0 = frame.
; Only this caller has separate, fresh output and no use for the resulting
; domain indices. General evaluate_frame callers keep their original ABI.
;
; With two ordered knots the first domain always wins, even outside the
; interval. Use the actual frame for the cubic and keep every rounding of
; 0x3B31BE. Each channel has its own relative offset and first knot. The
; fourth lane repeats z so it cannot change the exception flags. On the
; first other triple evaluate the remaining channels by the engine.
global animation_sample_track
animation_sample_track:
    push ebx
    push esi
    push edi
    mov edi, eax
    mov esi, ecx
    mov ebx, edx
    movaps xmm7, xmm0
    shufps xmm7, xmm7, 0
    comiss xmm7, xmm7           ; domain's invalid flag for a NaN frame
.xyz:
    cmp dword [esi], 2
    jne .rest
    cmp dword [esi + 8], 2
    jne .rest
    cmp dword [esi + 10h], 2
    jne .rest
    mov eax, [esi + 4]
    mov ecx, [esi + 0Ch]
    mov edx, [esi + 14h]
    add eax, esi
    lea ecx, [esi + ecx + 8]
    lea edx, [esi + edx + 10h]
    movq xmm0, [eax + 20h]      ; x0 x1
    movhps xmm0, [ecx + 20h]    ; x0 x1 y0 y1
    movq xmm1, [edx + 20h]      ; z0 z1
    movaps xmm2, xmm0
    shufps xmm0, xmm1, 08h      ; x0 y0 z0 z0
    shufps xmm2, xmm1, 5Dh      ; x1 y1 z1 z1
    movaps xmm1, xmm0
    cmpleps xmm1, xmm2
    movups xmm5, [ecx]          ; y coefficients before reusing ECX
    movmskps ecx, xmm1
    cmp ecx, 0Fh
    jne .rest
    movaps xmm6, xmm7
    subps xmm6, xmm0

    movups xmm0, [eax]          ; transpose three sets of {c0,c1,c2,c3}
    movups xmm2, [edx]
    movaps xmm3, xmm0
    unpcklps xmm0, xmm5
    unpckhps xmm3, xmm5
    movaps xmm4, xmm2
    unpcklps xmm2, xmm2
    unpckhps xmm4, xmm4
    movaps xmm1, xmm0
    movlhps xmm0, xmm2          ; c0
    shufps xmm1, xmm2, 0EEh     ; c1
    movaps xmm2, xmm3
    movlhps xmm2, xmm4          ; c2
    shufps xmm3, xmm4, 0EEh     ; c3
    mulps xmm3, xmm6
    addps xmm3, xmm2
    mulps xmm3, xmm6
    addps xmm3, xmm1
    mulps xmm3, xmm6
    addps xmm3, xmm0
    movq [edi], xmm3
    movhlps xmm3, xmm3
    movss [edi + 8], xmm3
    add esi, 18h
    add edi, 0Ch
    sub ebx, 3
    jnz .xyz
.done:
    pop edi
    pop esi
    pop ebx
    ret
.rest:
    sub esp, 24h                ; nine fresh domain indices
    xorps xmm0, xmm0
    movups [esp], xmm0
    movups [esp + 10h], xmm0
    movss [esp + 20h], xmm0
    mov eax, esp
    push ebx
    push eax
    sub esp, 4
    movss [esp], xmm7
    push esi
    push edi
    call engine_evaluate_frame
    add esp, 38h
    jmp .done
